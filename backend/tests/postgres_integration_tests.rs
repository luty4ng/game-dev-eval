//! Ports all 12 PostgreSQL integration tests from `tests/server.test.ts` plus legacy scrypt upgrade.
//!
//! Automatically runs when `TEST_DATABASE_URL` is set in the environment.

use std::collections::BTreeMap;
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, ORIGIN, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use tower::ServiceExt;

use game_eval_studio_server::build_app;
use game_eval_studio_server::config::{AccessMode, Config, NodeEnv};
use game_eval_studio_server::connect_pool;
use game_eval_studio_server::domain::{
    Difficulty, Dimension, Domain, Method as EvalMethod, Priority, Project, Requirement, Review,
    Rule, Task, Version, Visibility,
};
use game_eval_studio_server::postgres::{initialize_administrator, migrate};

const TEST_ORIGIN: &str = "http://localhost:3000";
const PASSWORD: &str = "test-only-long-password-739";

struct TestResponse {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    body: String,
}

impl TestResponse {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).expect("response body should be valid JSON")
    }

    fn cookie_pair(&self) -> Option<String> {
        self.headers
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .filter_map(|raw| raw.split(';').next())
            .map(str::trim)
            .find(|pair| !pair.ends_with('='))
            .map(str::to_owned)
    }

    fn set_cookie_headers(&self) -> String {
        self.headers
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect::<Vec<_>>()
            .join(" | ")
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "test helper mirrors HTTP request fields directly"
)]
async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    cookie: Option<&str>,
    origin: Option<&str>,
    remote_ip: IpAddr,
    extra_headers: &[(&str, &str)],
) -> TestResponse {
    let mut builder = Request::builder().method(method).uri(uri);
    if body.is_some() {
        builder = builder.header(CONTENT_TYPE, "application/json");
    }
    if let Some(origin) = origin {
        builder = builder.header(ORIGIN, origin);
    }
    if let Some(cookie) = cookie {
        builder = builder.header(COOKIE, cookie);
    }
    for (k, v) in extra_headers {
        builder = builder.header(*k, *v);
    }
    let payload = body.map_or_else(Body::empty, |v| Body::from(serde_json::to_vec(&v).unwrap()));
    let mut req = builder.body(payload).unwrap();
    req.extensions_mut()
        .insert(ConnectInfo(SocketAddr::new(remote_ip, 40000)));

    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let body = String::from_utf8_lossy(&bytes).into_owned();
    TestResponse {
        status,
        headers,
        body,
    }
}

fn demo_project() -> Project {
    let id = uuid::Uuid::new_v4().to_string();
    let task = Task {
        id: id.clone(),
        title: "GPU 驱动地形评测".to_owned(),
        brief: "实现程序化 GPU 地形与第一人称验证相机".to_owned(),
        domain: Domain::GraphicsAndTerrain,
        difficulty: Difficulty::Intermediate,
        engine: "Unity".to_owned(),
        engine_version: "6000.5.5f1".to_owned(),
        platform: "Windows".to_owned(),
        baseline: "示例仓库".to_owned(),
        scene: "示例场景".to_owned(),
        seed: "42".to_owned(),
        time_budget: 120.0,
        hardware: "示例设备".to_owned(),
        protocol: "Play Mode 验证".to_owned(),
        constraints: "程序化生成".to_owned(),
        deliverables: "工程源码".to_owned(),
        pass_threshold: 75.0,
        requirements: vec![Requirement {
            id: "REQ-001".to_owned(),
            title: "编译运行".to_owned(),
            domain: Domain::GraphicsAndTerrain,
            priority: Priority::P0,
            description: "进入 Play Mode 无异常".to_owned(),
            steps: "点击 Play".to_owned(),
            acceptance: "Console 0 错误".to_owned(),
        }],
        rules: vec![Rule {
            id: "RULE-001".to_owned(),
            title: "可运行性门槛".to_owned(),
            requirement_ids: vec!["REQ-001".to_owned()],
            dimension: Dimension::Runnability,
            method: EvalMethod::AutomatedRun,
            weight: 100.0,
            gate: true,
            visibility: Visibility::Public,
            evidence: "日志".to_owned(),
            anchors: [
                "编译失败".to_owned(),
                "运行崩溃".to_owned(),
                "有异常".to_owned(),
                "稳定运行".to_owned(),
                "零异常零警告".to_owned(),
            ],
        }],
    };
    Project {
        id,
        created_at: "2026-10-13T00:00:00.000Z".to_owned(),
        updated_at: "2026-10-13T00:00:00.000Z".to_owned(),
        task,
        review: Review {
            reviewer: String::new(),
            submission: String::new(),
            notes: String::new(),
            marks: BTreeMap::new(),
        },
        versions: Vec::new(),
        runs: Vec::new(),
    }
}

fn registration(token: &str, email: &str) -> Value {
    json!({
        "token": token,
        "email": email,
        "name": "测试专家",
        "password": PASSWORD,
    })
}

fn make_config(db_url: &str, app_url: &str, node_env: NodeEnv, access_mode: AccessMode) -> Config {
    Config {
        database_url: db_url.to_owned(),
        auth_secret: "integration-test-secret-at-least-32-chars".to_owned(),
        app_url: app_url.to_owned(),
        host: "127.0.0.1".to_owned(),
        port: 3000,
        node_env,
        access_mode,
        static_root: None,
        db_max_connections: 10,
    }
}

async fn run_invite(app: &Router, email: &str, admin_cookie: &str, ip: IpAddr) -> (String, String) {
    let resp = send(
        app,
        Method::POST,
        "/api/admin/invites",
        Some(json!({ "email": email })),
        Some(admin_cookie),
        Some(TEST_ORIGIN),
        ip,
        &[],
    )
    .await;
    assert_eq!(resp.status, StatusCode::OK, "invite failed: {}", resp.body);
    let body = resp.json();
    let id = body["id"].as_str().unwrap().to_owned();
    let url = body["url"].as_str().unwrap();
    let token = url.split("#invite=").nth(1).unwrap().to_owned();
    (id, token)
}

async fn run_login(app: &Router, email: &str, password: &str, ip: IpAddr) -> TestResponse {
    send(
        app,
        Method::POST,
        "/api/auth/sign-in/email",
        Some(json!({ "email": email, "password": password })),
        None,
        Some(TEST_ORIGIN),
        ip,
        &[],
    )
    .await
}

async fn reset_tables(pool: &PgPool) {
    sqlx::query(
        r#"TRUNCATE TABLE app_invite, app_preferences, app_workspace, session, account, verification, "rateLimit", "user" CASCADE"#,
    )
    .execute(pool)
    .await
    .expect("truncate test tables");
}

#[tokio::test]
async fn postgres_full_account_and_workspace_integration() {
    let Ok(db_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("Skipping PostgreSQL integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let pool = connect_pool(&db_url, 10).await.expect("connect test db");
    // Repeatable migrations
    migrate(&pool).await.expect("first migrate");
    migrate(&pool).await.expect("second migrate");
    reset_tables(&pool).await;

    let mut octet = 1_u8;
    let mut next_ip = || {
        let ip = IpAddr::V4(Ipv4Addr::new(127, 0, 1, octet));
        octet = octet.wrapping_add(1).max(1);
        ip
    };

    let config = make_config(&db_url, TEST_ORIGIN, NodeEnv::Test, AccessMode::Public);
    let app = build_app(pool.clone(), &config).expect("build app");

    // Initialize admin
    initialize_administrator(&pool, "admin@example.test", "管理员", PASSWORD)
        .await
        .expect("init admin");
    let signed_in = run_login(&app, "admin@example.test", PASSWORD, next_ip()).await;
    assert_eq!(signed_in.status, StatusCode::OK);
    let admin_cookie = signed_in.cookie_pair().expect("admin cookie");

    // 1. Requires real sessions and blocks uninvited or privileged signup
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace",
            None,
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[]
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/admin/users",
            None,
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[("x-user-id", "admin"), ("x-role", "admin")],
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/auth/sign-up/email",
            Some(registration(&"0".repeat(64), "bad@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(registration(&"0".repeat(64), "bad@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    let (_, member_token) = run_invite(&app, "member@example.test", &admin_cookie, next_ip()).await;
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(json!({
                "token": member_token,
                "email": "member@example.test",
                "name": "测试专家",
                "password": PASSWORD,
                "role": "admin"
            })),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(registration(&member_token, "other@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    // 2. Redeems an invitation once under concurrency, hashes password & token, HttpOnly cookies
    let (r1, r2) = tokio::join!(
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(registration(&member_token, "member@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        ),
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(registration(&member_token, "member@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
    );
    let mut reg_statuses = [r1.status.as_u16(), r2.status.as_u16()];
    reg_statuses.sort_unstable();
    assert_eq!(reg_statuses, [200, 400]);

    let sign_in = run_login(&app, "member@example.test", PASSWORD, next_ip()).await;
    assert_eq!(sign_in.status, StatusCode::OK);
    assert!(sign_in.set_cookie_headers().contains("HttpOnly"));
    let mut member_cookie = sign_in.cookie_pair().expect("member cookie");
    let member_id = sign_in.json()["user"]["id"].as_str().unwrap().to_owned();

    let stored_pw: String =
        sqlx::query_scalar(r#"SELECT password FROM account WHERE "userId" = $1"#)
            .bind(&member_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_ne!(stored_pw, PASSWORD);
    assert!(stored_pw.len() > 40);

    let stored_token_hash: String =
        sqlx::query_scalar("SELECT token_hash FROM app_invite WHERE email = $1")
            .bind("member@example.test")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_ne!(stored_token_hash, member_token);

    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/admin/users",
            None,
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        run_login(
            &app,
            "member@example.test",
            "wrong-long-test-password",
            next_ip()
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );

    // 3. Rejects expired and revoked invitations
    let (expired_id, expired_token) =
        run_invite(&app, "expired@example.test", &admin_cookie, next_ip()).await;
    sqlx::query(
        "UPDATE app_invite SET expires_at = now() - interval '1 second' WHERE id = $1::uuid",
    )
    .bind(&expired_id)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(registration(&expired_token, "expired@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    let (revoked_id, revoked_token) =
        run_invite(&app, "revoked@example.test", &admin_cookie, next_ip()).await;
    assert_eq!(
        send(
            &app,
            Method::DELETE,
            &format!("/api/admin/invites/{revoked_id}"),
            None,
            Some(&admin_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/register",
            Some(registration(&revoked_token, "revoked@example.test")),
            None,
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    // 4. Isolates account workspaces and prevents client identity overrides
    let data = json!({ "schemaVersion": 1, "projects": [demo_project()] });
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(json!({ "revision": 0, "data": data })),
            Some(&admin_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    let member_ws = send(
        &app,
        Method::GET,
        "/api/workspace",
        None,
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(
        member_ws.json()["data"]["projects"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(json!({ "revision": 0, "data": data, "userId": "admin" })),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace?userId=admin",
            None,
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .json()["data"]["projects"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    // 5. Persists personal defaults and validates numeric boundaries
    let preferences = json!({
        "engine": "Godot",
        "engineVersion": "4.5",
        "platform": "Windows",
        "difficulty": "进阶",
        "timeBudget": 60,
        "passThreshold": 75
    });
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/preferences",
            Some(json!({ "name": "专家 A", "preferences": preferences })),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    let member_me = send(
        &app,
        Method::GET,
        "/api/me",
        None,
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await
    .json();
    assert_eq!(member_me["preferences"]["engine"], "Godot");
    assert_eq!(member_me["preferences"]["timeBudget"], 60);

    let admin_me = send(
        &app,
        Method::GET,
        "/api/me",
        None,
        Some(&admin_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await
    .json();
    assert_eq!(admin_me["preferences"]["engine"], "Unity");

    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/preferences",
            Some(json!({
                "name": "专家 A",
                "preferences": {
                    "engine": "Godot",
                    "engineVersion": "4.5",
                    "platform": "Windows",
                    "difficulty": "进阶",
                    "timeBudget": -1,
                    "passThreshold": 75
                }
            })),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    // 6. Resolves simultaneous saves with one success and one conflict
    let save_payload = json!({
        "revision": 0,
        "data": { "schemaVersion": 1, "projects": [demo_project()] }
    });
    let (s1, s2) = tokio::join!(
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(save_payload.clone()),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        ),
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(save_payload),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
    );
    let mut save_statuses = [s1.status.as_u16(), s2.status.as_u16()];
    save_statuses.sort_unstable();
    assert_eq!(save_statuses, [200, 409]);
    let after_save = send(
        &app,
        Method::GET,
        "/api/workspace",
        None,
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await
    .json();
    assert_eq!(after_save["revision"], 1);

    // 7. Keeps frozen versions immutable after JSONB roundtrip
    let mut ws: game_eval_studio_server::domain::Workspace =
        serde_json::from_value(after_save["data"].clone()).unwrap();
    ws.projects[0].task.baseline = "repo@abcd1234".to_owned();
    ws.projects[0].task.scene = "Assets/Main.unity".to_owned();
    ws.projects[0].task.hardware = "Windows RTX 3060 16GB 1080p".to_owned();
    let frozen_task = ws.projects[0].task.clone();
    ws.projects[0].versions.push(Version {
        id: uuid::Uuid::new_v4().to_string(),
        number: 1,
        created_at: "2026-10-13T00:00:00.000Z".to_owned(),
        reviewer: "专家 A".to_owned(),
        note: "校准完成".to_owned(),
        task: frozen_task,
    });
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(json!({ "revision": 1, "data": ws })),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );

    let roundtrip = send(
        &app,
        Method::GET,
        "/api/workspace",
        None,
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await
    .json();
    let mut roundtrip_data = roundtrip["data"].clone();
    roundtrip_data["projects"][0]["task"]["title"] = json!("新草稿");
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(json!({ "revision": 2, "data": roundtrip_data })),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    roundtrip_data["projects"][0]["versions"][0]["task"]["title"] = json!("篡改历史");
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/workspace",
            Some(json!({ "revision": 3, "data": roundtrip_data })),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );

    // 8. Requires same-origin writes and never caches private responses
    assert_eq!(
        send(
            &app,
            Method::PUT,
            "/api/preferences",
            Some(json!({})),
            Some(&member_cookie),
            Some("https://evil.example"),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/auth/sign-out",
            Some(json!({})),
            Some(&member_cookie),
            None,
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let ws_resp = send(
        &app,
        Method::GET,
        "/api/workspace",
        None,
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(
        ws_resp
            .headers
            .get(CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );

    // 9. Changes passwords, validates INVALID_PASSWORD, and revokes other devices
    let second_cookie = run_login(&app, "member@example.test", PASSWORD, next_ip())
        .await
        .cookie_pair()
        .unwrap();
    let bad_pw = send(
        &app,
        Method::POST,
        "/api/auth/change-password",
        Some(json!({
            "currentPassword": "wrong-current-password",
            "newPassword": format!("{PASSWORD}-changed"),
            "revokeOtherSessions": true
        })),
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(bad_pw.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_pw.json()["code"], "INVALID_PASSWORD");

    let changed = send(
        &app,
        Method::POST,
        "/api/auth/change-password",
        Some(json!({
            "currentPassword": PASSWORD,
            "newPassword": format!("{PASSWORD}-changed"),
            "revokeOtherSessions": true
        })),
        Some(&member_cookie),
        Some(TEST_ORIGIN),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(changed.status, StatusCode::OK);
    if let Some(rotated) = changed.cookie_pair() {
        member_cookie = rotated;
    }
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace",
            None,
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace",
            None,
            Some(&second_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        run_login(&app, "member@example.test", PASSWORD, next_ip())
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let new_login = run_login(
        &app,
        "member@example.test",
        &format!("{PASSWORD}-changed"),
        next_ip(),
    )
    .await;
    assert_eq!(new_login.status, StatusCode::OK);
    member_cookie = new_login.cookie_pair().unwrap();

    // 10. Disables users immediately, revokes sessions, and supports re-enabling
    assert_eq!(
        send(
            &app,
            Method::PUT,
            &format!("/api/admin/users/{member_id}"),
            Some(json!({ "disabled": true })),
            Some(&admin_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace",
            None,
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        run_login(
            &app,
            "member@example.test",
            &format!("{PASSWORD}-changed"),
            next_ip(),
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send(
            &app,
            Method::PUT,
            &format!("/api/admin/users/{member_id}"),
            Some(json!({ "disabled": false })),
            Some(&admin_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    let reenabled = run_login(
        &app,
        "member@example.test",
        &format!("{PASSWORD}-changed"),
        next_ip(),
    )
    .await;
    assert_eq!(reenabled.status, StatusCode::OK);
    member_cookie = reenabled.cookie_pair().unwrap();
    assert_eq!(
        send(
            &app,
            Method::POST,
            "/api/auth/sign-out",
            Some(json!({})),
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace",
            None,
            Some(&member_cookie),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );

    // 11. Uses Secure production cookies and rate-limits login using actual peer IP
    let prod_config = make_config(
        &db_url,
        "https://gameeval.example.test",
        NodeEnv::Production,
        AccessMode::Public,
    );
    let prod_app = build_app(pool.clone(), &prod_config).unwrap();
    let prod_login = send(
        &prod_app,
        Method::POST,
        "/api/auth/sign-in/email",
        Some(json!({ "email": "admin@example.test", "password": PASSWORD })),
        None,
        Some("https://gameeval.example.test"),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(prod_login.status, StatusCode::OK);
    let prod_cookies = prod_login.set_cookie_headers();
    assert!(prod_cookies.contains("Secure"));
    assert!(prod_cookies.contains("HttpOnly"));

    let fixed_peer = IpAddr::V4(Ipv4Addr::new(127, 0, 2, 50));
    for n in 0..11_u8 {
        let spoofed = format!("127.0.3.{n}");
        let res = send(
            &app,
            Method::POST,
            "/api/auth/sign-in/email",
            Some(json!({ "email": "missing@example.test", "password": PASSWORD })),
            None,
            Some(TEST_ORIGIN),
            fixed_peer,
            &[("x-app-client-ip", &spoofed)],
        )
        .await;
        assert_eq!(
            res.status,
            if n == 10 {
                StatusCode::TOO_MANY_REQUESTS
            } else {
                StatusCode::UNAUTHORIZED
            },
            "iteration {n} returned {}",
            res.status
        );
    }

    // 12. Supports stdin-only password recovery CLI and refuses second initial admin
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_game-eval-studio-server"));
    let run_cli = |cmd: &str, payload: Value| {
        let mut child = Command::new(&bin)
            .arg(cmd)
            .env("DATABASE_URL", &db_url)
            .env("AUTH_SECRET", "integration-test-secret-at-least-32-chars")
            .env("APP_URL", TEST_ORIGIN)
            .env("NODE_ENV", "test")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rust cli");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(serde_json::to_string(&payload).unwrap().as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.code(), combined)
    };

    let existing_session = run_login(
        &app,
        "member@example.test",
        &format!("{PASSWORD}-changed"),
        next_ip(),
    )
    .await
    .cookie_pair()
    .unwrap();
    let recovery_pw = format!("{PASSWORD}-recovered");
    let (code, output) = run_cli(
        "reset-password",
        json!({ "email": "member@example.test", "password": recovery_pw }),
    );
    assert_eq!(code, Some(0), "reset-password output: {output}");
    assert!(!output.contains(&recovery_pw));
    assert_eq!(
        send(
            &app,
            Method::GET,
            "/api/workspace",
            None,
            Some(&existing_session),
            Some(TEST_ORIGIN),
            next_ip(),
            &[],
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        run_login(&app, "member@example.test", &recovery_pw, next_ip())
            .await
            .status,
        StatusCode::OK
    );

    let (second_code, _) = run_cli(
        "admin",
        json!({ "email": "second-admin@example.test", "name": "管理员 2", "password": PASSWORD }),
    );
    assert_eq!(second_code, Some(1));
    let second_admin_row =
        sqlx::query(r#"SELECT id FROM "user" WHERE email = 'second-admin@example.test'"#)
            .fetch_optional(&pool)
            .await
            .unwrap();
    assert!(second_admin_row.is_none());

    // 13. Supports production SSH access with HttpOnly (non-Secure) cookies and exact loopback Origin
    let ssh_config = make_config(
        &db_url,
        "http://127.0.0.1:3000",
        NodeEnv::Production,
        AccessMode::Ssh,
    );
    let ssh_app = build_app(pool.clone(), &ssh_config).unwrap();
    let ssh_login = send(
        &ssh_app,
        Method::POST,
        "/api/auth/sign-in/email",
        Some(json!({ "email": "admin@example.test", "password": PASSWORD })),
        None,
        Some("http://127.0.0.1:3000"),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(ssh_login.status, StatusCode::OK);
    let ssh_cookies = ssh_login.set_cookie_headers();
    assert!(ssh_cookies.contains("HttpOnly"));
    assert!(!ssh_cookies.contains("; Secure"));

    let ssh_foreign = send(
        &ssh_app,
        Method::POST,
        "/api/auth/sign-in/email",
        Some(json!({ "email": "admin@example.test", "password": PASSWORD })),
        None,
        Some("http://example.test"),
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(ssh_foreign.status, StatusCode::FORBIDDEN);

    // 14. Legacy Better Auth scrypt password verifies and transparently upgrades to Argon2id
    let legacy_scrypt = "675340a22a8feb7b4e89cc39cbaeec59:389693a4e34808059e387ec98a1c0c3aea047335fe1a943866d1f82c625f8228b1660ffcbaf32a6fc25940cab6da6a4ec6a5ebfce1685a49f7a9fb65bc6fa349";
    sqlx::query(
        r#"UPDATE account SET password = $1 WHERE "userId" = $2 AND "providerId" = 'credential'"#,
    )
    .bind(legacy_scrypt)
    .bind(&member_id)
    .execute(&pool)
    .await
    .unwrap();
    let legacy_login = run_login(
        &app,
        "member@example.test",
        "test-password-123456",
        next_ip(),
    )
    .await;
    assert_eq!(legacy_login.status, StatusCode::OK);
    let upgraded_row = sqlx::query(r#"SELECT password FROM account WHERE "userId" = $1"#)
        .bind(&member_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let upgraded_hash: String = upgraded_row.try_get("password").unwrap();
    assert!(upgraded_hash.starts_with("$argon2id$"));

    // 15. Health endpoint returns 200 ok
    let health = send(
        &app,
        Method::GET,
        "/health",
        None,
        None,
        None,
        next_ip(),
        &[],
    )
    .await;
    assert_eq!(health.status, StatusCode::OK);
    assert_eq!(health.json()["status"], "ok");

    pool.close().await;
}
