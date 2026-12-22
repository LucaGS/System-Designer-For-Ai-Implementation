use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::{AppState, ensure_admin_password, router};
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
            app: router(AppState::new(pool, true), Path::new("missing")),
            cookie: String::new(),
        }
    }

    async fn signed_in(pool: PgPool) -> Self {
        ensure_admin_password(&pool, Some(PASSWORD)).await.unwrap();
        let mut client = Self::anonymous(pool);
        assert_eq!(client.login(PASSWORD).await, StatusCode::NO_CONTENT);
        client
    }

    /// A second client of the same server, signed in with a new account.
    async fn invite(&self, name: &str) -> Self {
        let (status, link) = self
            .send("POST", "/api/users", Some(json!({ "name": name })))
            .await;
        assert_eq!(status, StatusCode::CREATED);
        let mut client = Self {
            app: self.app.clone(),
            cookie: String::new(),
        };
        let path = format!("/api/password-links/{}", link["token"].as_str().unwrap());
        let body = json!({ "password": PASSWORD });
        assert_eq!(
            client.authenticate(&path, body).await,
            StatusCode::NO_CONTENT
        );
        client
    }

    async fn create_design(&self) -> String {
        let (status, created) = self
            .send(
                "POST",
                "/api/designs",
                Some(json!({ "document": example() })),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED);
        format!("/api/designs/{}", created["id"].as_str().unwrap())
    }

    async fn share(&self, design: &str, name: &str, role: &str) -> StatusCode {
        let body = json!({ "name": name, "role": role });
        self.send("PUT", &format!("{design}/shares"), Some(body))
            .await
            .0
    }

    async fn status(&self, method: &str, path: &str, body: Option<Value>) -> StatusCode {
        self.send(method, path, body).await.0
    }

    async fn login(&mut self, password: &str) -> StatusCode {
        self.login_as("admin", password).await
    }

    async fn login_as(&mut self, name: &str, password: &str) -> StatusCode {
        let body = json!({ "name": name, "password": password });
        self.authenticate("/api/login", body).await
    }

    /// Sends a request that starts a session and keeps its cookie.
    async fn authenticate(&mut self, path: &str, body: Value) -> StatusCode {
        let request = Request::post(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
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
    ensure_admin_password(&pool, Some(PASSWORD)).await.unwrap();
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
    ensure_admin_password(&pool, Some(PASSWORD)).await.unwrap();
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
    ensure_admin_password(&pool, Some(PASSWORD)).await.unwrap();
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

fn change() -> Option<Value> {
    Some(json!({ "version": 1, "document": example() }))
}

#[sqlx::test]
async fn the_first_password_is_only_set_once(pool: PgPool) {
    assert!(ensure_admin_password(&pool, None).await.is_err());
    assert!(ensure_admin_password(&pool, Some("short")).await.is_err());
    let mut client = Client::signed_in(pool.clone()).await;
    ensure_admin_password(&pool, Some("another long password"))
        .await
        .unwrap();
    assert_eq!(client.login(PASSWORD).await, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn only_admins_manage_accounts(pool: PgPool) {
    let admin = Client::signed_in(pool).await;
    let ada = admin.invite("Ada").await;
    let (_, session) = ada.send("GET", "/api/session", None).await;
    assert_eq!(
        (&session["name"], &session["isAdmin"]),
        (&json!("Ada"), &json!(false))
    );
    let ada_path = format!("/api/users/{}", session["id"].as_str().unwrap());

    let link_path = format!("{ada_path}/password-link");
    for (method, path, body) in [
        ("GET", "/api/users", None),
        ("POST", "/api/users", Some(json!({ "name": "Eve" }))),
        ("PATCH", &ada_path, Some(json!({ "isAdmin": true }))),
        ("POST", &link_path, None),
    ] {
        assert_eq!(
            ada.status(method, path, body).await,
            StatusCode::FORBIDDEN,
            "{method} {path}"
        );
    }

    let same_name = Some(json!({ "name": "ADA" }));
    assert_eq!(
        admin.status("POST", "/api/users", same_name).await,
        StatusCode::CONFLICT
    );
    let (_, own) = admin.send("GET", "/api/session", None).await;
    let own_path = format!("/api/users/{}", own["id"].as_str().unwrap());
    let demote = Some(json!({ "isAdmin": false }));
    assert_eq!(
        admin.status("PATCH", &own_path, demote).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test]
async fn a_disabled_account_is_locked_out(pool: PgPool) {
    let admin = Client::signed_in(pool).await;
    let mut ada = admin.invite("Ada").await;
    let (_, session) = ada.send("GET", "/api/session", None).await;
    let path = format!("/api/users/{}", session["id"].as_str().unwrap());

    let disable = |disabled: bool| Some(json!({ "disabled": disabled }));
    admin.status("PATCH", &path, disable(true)).await;
    assert_eq!(
        ada.status("GET", "/api/session", None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        ada.login_as("Ada", PASSWORD).await,
        StatusCode::UNAUTHORIZED
    );
    admin.status("PATCH", &path, disable(false)).await;
    assert_eq!(ada.login_as("ada", PASSWORD).await, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn a_password_link_works_once_and_until_it_expires(pool: PgPool) {
    let admin = Client::signed_in(pool.clone()).await;
    let (_, link) = admin
        .send("POST", "/api/users", Some(json!({ "name": "Ada" })))
        .await;
    let path = format!("/api/password-links/{}", link["token"].as_str().unwrap());
    let mut ada = Client::anonymous(pool.clone());
    let (_, invited) = ada.send("GET", &path, None).await;
    assert_eq!(invited["name"], "Ada");

    let short = json!({ "password": "short" });
    assert_eq!(
        ada.authenticate(&path, short).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let body = json!({ "password": PASSWORD });
    assert_eq!(
        ada.authenticate(&path, body.clone()).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ada.authenticate(&path, body.clone()).await,
        StatusCode::NOT_FOUND
    );

    let (_, session) = ada.send("GET", "/api/session", None).await;
    let reset = format!(
        "/api/users/{}/password-link",
        session["id"].as_str().unwrap()
    );
    let (_, link) = admin.send("POST", &reset, None).await;
    let path = format!("/api/password-links/{}", link["token"].as_str().unwrap());
    sqlx::query("update password_links set expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(ada.authenticate(&path, body).await, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn changing_the_password_signs_out_other_devices(pool: PgPool) {
    let client = Client::signed_in(pool.clone()).await;
    let mut other_device = Client::signed_in(pool).await;
    let new = "a completely new password";
    let change = |current: &str| Some(json!({ "current": current, "new": new }));
    let path = "/api/account/password";
    assert_eq!(
        client.status("PUT", path, change("wrong")).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        client.status("PUT", path, change(PASSWORD)).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        client.status("GET", "/api/session", None).await,
        StatusCode::OK
    );
    assert_eq!(
        other_device.status("GET", "/api/session", None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(other_device.login(PASSWORD).await, StatusCode::UNAUTHORIZED);
    assert_eq!(other_device.login(new).await, StatusCode::NO_CONTENT);
}

#[sqlx::test]
async fn roles_decide_what_someone_may_do(pool: PgPool) {
    let owner = Client::signed_in(pool).await;
    let ada = owner.invite("Ada").await;
    owner.invite("Bob").await;

    for (role, may_edit, may_manage) in [
        ("viewer", false, false),
        ("editor", true, false),
        ("manager", true, true),
    ] {
        let design = owner.create_design().await;
        assert_eq!(
            ada.status("GET", &design, None).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            owner.share(&design, "ada", role).await,
            StatusCode::NO_CONTENT
        );

        let (status, read) = ada.send("GET", &design, None).await;
        assert_eq!((status, &read["access"]), (StatusCode::OK, &json!(role)));
        let (_, list) = ada.send("GET", "/api/designs", None).await;
        assert_eq!(
            (&list[0]["access"], &list[0]["owner"]),
            (&json!(role), &json!("admin"))
        );

        let allowed = |may: bool, status| if may { status } else { StatusCode::FORBIDDEN };
        assert_eq!(
            ada.status("PUT", &design, change()).await,
            allowed(may_edit, StatusCode::OK),
            "{role}"
        );
        assert_eq!(
            ada.share(&design, "Bob", "viewer").await,
            allowed(may_manage, StatusCode::NO_CONTENT),
            "{role}"
        );
        for (method, path) in [("GET", "sharing"), ("PUT", "public-link")] {
            assert_eq!(
                ada.status(method, &format!("{design}/{path}"), None).await,
                allowed(may_manage, StatusCode::OK),
                "{role} {path}"
            );
        }
        assert_eq!(
            ada.status("DELETE", &format!("{design}/public-link"), None)
                .await,
            allowed(may_manage, StatusCode::NO_CONTENT),
            "{role}"
        );
        assert_eq!(
            ada.status("DELETE", &design, None).await,
            StatusCode::FORBIDDEN,
            "{role}"
        );
    }
}

#[sqlx::test]
async fn a_share_can_be_changed_and_ended(pool: PgPool) {
    let owner = Client::signed_in(pool).await;
    let ada = owner.invite("Ada").await;
    let bob = owner.invite("Bob").await;
    let design = owner.create_design().await;
    owner.share(&design, "Ada", "editor").await;
    owner.share(&design, "Ada", "viewer").await;
    owner.share(&design, "Bob", "viewer").await;
    for name in ["admin", "Nobody"] {
        assert_eq!(
            owner.share(&design, name, "viewer").await,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    let (_, sharing) = owner.send("GET", &format!("{design}/sharing"), None).await;
    assert_eq!(sharing["shares"].as_array().unwrap().len(), 2);
    assert_eq!(sharing["shares"][0]["role"], "viewer");
    let path_of = |i: usize| {
        let id = sharing["shares"][i]["userId"].as_str().unwrap();
        format!("{design}/shares/{id}")
    };

    // Viewers can only end their own access.
    assert_eq!(
        ada.status("DELETE", &path_of(1), None).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        ada.status("DELETE", &path_of(0), None).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ada.status("GET", &design, None).await,
        StatusCode::NOT_FOUND
    );
    owner.status("DELETE", &path_of(1), None).await;
    assert_eq!(
        bob.status("GET", &design, None).await,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test]
async fn rules_are_saved_unchanged_and_cannot_leave_their_folder(pool: PgPool) {
    let client = Client::signed_in(pool).await;
    let with_rule = |file: &str| {
        let mut document = example();
        document["counters"]["RULE"] = json!(1);
        document["rules"] = json!([{
            "id": "RULE-1",
            "file": file,
            "content": "---\r\npaths: \"src/**\"\r\n---\r\n# Größe\t\n",
        }]);
        json!({ "document": document })
    };
    let (status, created) = client
        .send("POST", "/api/designs", Some(with_rule("Prüfung-1.0.md")))
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let path = format!("/api/designs/{}", created["id"].as_str().unwrap());
    let (_, read) = client.send("GET", &path, None).await;
    assert_eq!(read["document"], with_rule("Prüfung-1.0.md")["document"]);

    for file in ["../CLAUDE.md", "a/b.md", "a\\b.md", ".md", "rules.txt"] {
        assert_eq!(
            client
                .status("POST", "/api/designs", Some(with_rule(file)))
                .await,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{file}"
        );
    }
}

#[sqlx::test]
async fn a_public_link_shows_the_design_until_it_is_removed(pool: PgPool) {
    let owner = Client::signed_in(pool.clone()).await;
    let visitor = Client::anonymous(pool);
    let mut document = example();
    document["project"]["repository"] =
        json!({ "url": "https://github.com/octo/secret", "commit": "a".repeat(40) });
    document["elements"][0]["origin"] = json!({ "files": ["src/secret.rs"] });
    document["rules"] = json!([{ "id": "RULE-1", "file": "clean-code.md", "content": "# Intern" }]);
    let (status, created) = owner
        .send(
            "POST",
            "/api/designs",
            Some(json!({ "document": document })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
    let design = format!("/api/designs/{}", created["id"].as_str().unwrap());
    let link = format!("{design}/public-link");

    let (_, first) = owner.send("PUT", &link, None).await;
    let (_, again) = owner.send("PUT", &link, None).await;
    assert_eq!(first, again);
    let public = format!("/api/public/{}", first["token"].as_str().unwrap());
    let (status, shown) = visitor.send("GET", &public, None).await;
    // Neither the repository, nor files, nor rules, nor anything about accounts is public.
    assert_eq!(
        (status, shown),
        (StatusCode::OK, json!({ "document": example() }))
    );

    for method in ["PUT", "POST", "DELETE"] {
        assert_eq!(
            visitor.status(method, &public, change()).await,
            StatusCode::METHOD_NOT_ALLOWED
        );
    }
    assert_eq!(
        visitor.status("PUT", &design, change()).await,
        StatusCode::UNAUTHORIZED
    );

    owner.send("DELETE", &link, None).await;
    assert_eq!(
        visitor.status("GET", &public, None).await,
        StatusCode::NOT_FOUND
    );
    let (_, renewed) = owner.send("PUT", &link, None).await;
    assert_ne!(first, renewed);
}
