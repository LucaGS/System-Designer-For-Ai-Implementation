use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use tokio::{sync::Semaphore, task::spawn_blocking};

use crate::error::ApiError;

const MIN_CHARS: usize = 12;
const MAX_CHARS: usize = 200;
const MAX_ATTEMPTS: u32 = 10;
/// Of all unknown devices together for one name. High, because reaching it locks out new devices.
const MAX_ATTEMPTS_FOR_NAME: u32 = 100;
const ATTEMPT_WINDOW: Duration = Duration::from_secs(60);
/// Every hash needs about 20 MB of memory and a full CPU core.
const MAX_PARALLEL_HASHES: usize = 2;

/// Compared when there is no account, so that the response time does not reveal which names exist.
static UNKNOWN_USER_HASH: LazyLock<String> = LazyLock::new(|| hash_blocking("unknown user"));

/// Where a password comes from. Attempts are counted apart, so that strangers with wrong passwords
/// do not lock out the person to whom the account belongs.
pub enum Origin<'a> {
    /// Already signed in, or signed in on this device before. The text is unique to it.
    Known(String),
    Unknown {
        name: &'a str,
        address: Option<IpAddr>,
    },
}

impl Origin<'_> {
    /// What the attempt counts for, with the limit of each.
    fn counters(&self) -> Vec<(String, u32)> {
        match self {
            Self::Known(key) => vec![(format!("known {key}"), MAX_ATTEMPTS)],
            Self::Unknown { name, address } => vec![
                (format!("address {}", network(*address)), MAX_ATTEMPTS),
                (
                    format!("name {}", name.to_lowercase()),
                    MAX_ATTEMPTS_FOR_NAME,
                ),
            ],
        }
    }
}

/// Whoever has an IPv6 connection has at least 2^64 addresses, which only differ in the second half.
fn network(address: Option<IpAddr>) -> String {
    match address.map(|address| address.to_canonical()) {
        Some(IpAddr::V6(address)) => format!("{:?}", &address.segments()[..4]),
        Some(address) => address.to_string(),
        None => String::new(),
    }
}

/// Hashes and compares passwords and slows down guessing.
#[derive(Clone)]
pub struct Passwords {
    hashing: Arc<Semaphore>,
    attempts: Arc<Mutex<HashMap<String, (Instant, u32)>>>,
}

impl Passwords {
    pub fn new() -> Self {
        Self {
            hashing: Arc::new(Semaphore::new(MAX_PARALLEL_HASHES)),
            attempts: Arc::default(),
        }
    }

    pub async fn hash(&self, password: String) -> String {
        self.run(move || hash_blocking(&password)).await
    }

    /// Whether the password belongs to the hash. Fails after too many attempts.
    pub async fn verify(
        &self,
        origin: Origin<'_>,
        password: String,
        hash: Option<String>,
    ) -> Result<bool, ApiError> {
        let counters = origin.counters();
        // Counting before comparing also limits attempts that are sent at the same time.
        self.count_attempt(&counters)?;
        let correct = self
            .run(move || {
                let known = hash.is_some();
                let hash = hash.as_ref().unwrap_or(&UNKNOWN_USER_HASH);
                let hash = PasswordHash::new(hash).expect("stored hashes are valid");
                let matches = Argon2::default().verify_password(password.as_bytes(), &hash);
                known && matches.is_ok()
            })
            .await;
        if correct {
            self.forget_attempt(&counters);
        }
        Ok(correct)
    }

    fn count_attempt(&self, counters: &[(String, u32)]) -> Result<(), ApiError> {
        let mut attempts = self.lock();
        attempts.retain(|_, (start, _)| start.elapsed() < ATTEMPT_WINDOW);
        let full = |(key, limit): &(String, u32)| {
            attempts.get(key).is_some_and(|(_, count)| count >= limit)
        };
        if counters.iter().any(full) {
            return Err(ApiError::TooManyAttempts);
        }
        for (key, _) in counters {
            let (_, count) = attempts
                .entry(key.clone())
                .or_insert_with(|| (Instant::now(), 0));
            *count += 1;
        }
        Ok(())
    }

    /// Only takes back the attempt itself. Otherwise someone with an account of their own could guess
    /// the passwords of others without end.
    fn forget_attempt(&self, counters: &[(String, u32)]) {
        let mut attempts = self.lock();
        for (key, _) in counters {
            if let Some((_, count)) = attempts.get_mut(key) {
                *count = count.saturating_sub(1);
            }
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, (Instant, u32)>> {
        self.attempts.lock().unwrap_or_else(|e| e.into_inner())
    }

    async fn run<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> T {
        let permit = self.hashing.clone().acquire_owned().await;
        spawn_blocking(move || {
            // Held by the task itself: it keeps running when the client disconnects.
            let _permit = permit;
            work()
        })
        .await
        .unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()))
    }
}

pub fn check_length(password: &str) -> Result<(), ApiError> {
    if (MIN_CHARS..=MAX_CHARS).contains(&password.chars().count()) {
        Ok(())
    } else {
        Err(ApiError::PasswordLength)
    }
}

pub fn hash_blocking(password: &str) -> String {
    Argon2::default()
        .hash_password(password.as_bytes())
        .expect("the default parameters are valid")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_ipv6_addresses_count_as_one() {
        let of = |text: &str| network(Some(text.parse().unwrap()));
        assert_eq!(of("2001:db8:1:2::1"), of("2001:db8:1:2:ffff::9"));
        assert_ne!(of("2001:db8:1:2::1"), of("2001:db8:1:3::1"));
        assert_eq!(of("::ffff:203.0.113.7"), of("203.0.113.7"));
        assert_ne!(of("203.0.113.7"), of("203.0.113.8"));
    }
}
