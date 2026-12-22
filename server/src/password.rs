use std::{
    collections::HashMap,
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
const ATTEMPT_WINDOW: Duration = Duration::from_secs(60);
/// Every hash needs about 20 MB of memory and a full CPU core.
const MAX_PARALLEL_HASHES: usize = 2;

/// Compared when there is no account, so that the response time does not reveal which names exist.
static UNKNOWN_USER_HASH: LazyLock<String> = LazyLock::new(|| hash_blocking("unknown user"));

/// Hashes and compares passwords and slows down guessing for each account.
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

    /// Whether the password belongs to the hash. Fails after too many attempts for the same name.
    pub async fn verify(
        &self,
        name: &str,
        password: String,
        hash: Option<String>,
    ) -> Result<bool, ApiError> {
        let key = name.to_lowercase();
        // Counting before comparing also limits attempts that are sent at the same time.
        self.count_attempt(&key)?;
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
            self.lock().remove(&key);
        }
        Ok(correct)
    }

    fn count_attempt(&self, key: &str) -> Result<(), ApiError> {
        let mut attempts = self.lock();
        attempts.retain(|_, (start, _)| start.elapsed() < ATTEMPT_WINDOW);
        let (_, count) = attempts
            .entry(key.to_owned())
            .or_insert_with(|| (Instant::now(), 0));
        if *count >= MAX_ATTEMPTS {
            return Err(ApiError::TooManyAttempts);
        }
        *count += 1;
        Ok(())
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
