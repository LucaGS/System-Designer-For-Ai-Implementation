use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::{AppState, router};
use sqlx::PgPool;
use tower::ServiceExt;

const PASSWORD: &str = "correct horse battery";

struct Client {
    app: Router,
    cookie: String,
}

impl Client {
    fn anonymous(pool: PgPool) -> Self {
        Self {
            app: router(AppState::new(pool, PASSWORD, true), Path::new("missing")),
            cookie: String::new(),
        }
    }

    async fn signed_in(pool: PgPool) -> Self {
        let mut client = Self::anonymous(pool);
        assert_eq!(client.login(PASSWORD).await, StatusCode::NO_CONTENT);
        client
    }

    async fn login(&mut self, password: &str) -> StatusCode {
        let request = Request::post("/api/login")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "password": password }).to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        if let Some(cookie) = response.headers().get(header::SET_COOKIE) {
            let cookie = cookie.to_str().unwrap();
            assert!(cookie.contains("HttpOnly") && cookie.contains("Secure"));
            self.cookie = cookie.split(';').next().unwrap().to_owned();
        }
        response.status()
    }

    async fn send(&self, method: &str, path: &str, body: Option<Value>) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.map_or(Body::empty(), |body| Body::from(body.to_string())))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
}

fn example() -> Value {
    serde_json::from_str(include_str!(
        "../../docs/beispiel-link-sammlung/design.json"
    ))
    .unwrap()
}

#[sqlx::test]
async fn designs_need_a_session(pool: PgPool) {
    let mut client = Client::anonymous(pool);
    let (status, _) = client.send("GET", "/api/designs", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    assert_eq!(client.login("wrong").await, StatusCode::UNAUTHORIZED);
    assert_eq!(client.login(PASSWORD).await, StatusCode::NO_CONTENT);
    let (status, _) = client.send("GET", "/api/designs", None).await;
    assert_eq!(status, StatusCode::OK);

    client.send("POST", "/api/logout", None).await;
    let (status, _) = client.send("GET", "/api/designs", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn guessing_the_password_is_limited(pool: PgPool) {
    let mut client = Client::anonymous(pool);
    for _ in 0..10 {
        assert_eq!(client.login("wrong").await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(client.login(PASSWORD).await, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test]
async fn a_design_can_be_created_read_changed_and_deleted(pool: PgPool) {
    let client = Client::signed_in(pool).await;
    let (status, created) = client
        .send(
            "POST",
            "/api/designs",
            Some(json!({ "document": example() })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let path = format!("/api/designs/{}", created["id"].as_str().unwrap());

    let (_, design) = client.send("GET", &path, None).await;
    assert_eq!(design["document"], example());

    let mut changed = example();
    changed["project"]["name"] = json!("Neuer Name");
    let (status, saved) = client
        .send(
            "PUT",
            &path,
            Some(json!({ "version": 1, "document": changed })),
        )
        .await;
    assert_eq!((status, &saved["version"]), (StatusCode::OK, &json!(2)));

    let (_, list) = client.send("GET", "/api/designs", None).await;
    assert_eq!(list[0]["name"], "Neuer Name");

    let (status, _) = client.send("DELETE", &path, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = client.send("GET", &path, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn an_outdated_version_does_not_overwrite(pool: PgPool) {
    let client = Client::signed_in(pool).await;
    let (_, created) = client
        .send(
            "POST",
            "/api/designs",
            Some(json!({ "document": example() })),
        )
        .await;
    let path = format!("/api/designs/{}", created["id"].as_str().unwrap());
    let body = json!({ "version": 1, "document": example() });
    client.send("PUT", &path, Some(body.clone())).await;
    let (status, error) = client.send("PUT", &path, Some(body)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["error"]["code"], "conflict");
}

#[sqlx::test]
async fn a_document_that_breaks_the_schema_is_rejected(pool: PgPool) {
    let client = Client::signed_in(pool).await;
    let mut document = example();
    document["elements"][0]["kind"] = json!("unknown");
    let (status, error) = client
        .send(
            "POST",
            "/api/designs",
            Some(json!({ "document": document })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error["error"]["code"], "invalid_document");
}

#[sqlx::test]
async fn designs_of_other_users_stay_hidden(pool: PgPool) {
    let id: uuid::Uuid = sqlx::query_scalar(
        "with other as (insert into users (name) values ('other') returning id)
         insert into designs (owner_id, document) select id, $1 from other returning id",
    )
    .bind(example())
    .fetch_one(&pool)
    .await
    .unwrap();
    let client = Client::signed_in(pool).await;
    let path = format!("/api/designs/{id}");
    let body = json!({ "version": 1, "document": example() });
    for (method, body) in [("GET", None), ("PUT", Some(body)), ("DELETE", None)] {
        let (status, _) = client.send(method, &path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
    }
}

#[sqlx::test]
async fn only_github_addresses_can_be_imported(pool: PgPool) {
    let url = json!({ "url": "https://gitlab.com/octo/demo" });
    let mut client = Client::anonymous(pool);
    let (status, _) = client
        .send("POST", "/api/designs/import", Some(url.clone()))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    client.login(PASSWORD).await;
    let (status, error) = client.send("POST", "/api/designs/import", Some(url)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error["error"]["code"], "import_failed");
    let (_, list) = client.send("GET", "/api/designs", None).await;
    assert_eq!(list, json!([]));
}
