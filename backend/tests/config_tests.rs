//! Ports `tests/config.test.ts`.

use std::collections::HashMap;

use game_eval_studio_server::config::{AccessMode, Config};

fn base_env() -> HashMap<String, String> {
    HashMap::from([
        (
            "DATABASE_URL".to_owned(),
            "postgres://app:test@localhost/app".to_owned(),
        ),
        (
            "AUTH_SECRET".to_owned(),
            "test-only-independent-secret-32characters".to_owned(),
        ),
        (
            "APP_URL".to_owned(),
            "https://gameeval.example.test".to_owned(),
        ),
        ("NODE_ENV".to_owned(), "production".to_owned()),
    ])
}

#[test]
fn enforces_https_exact_public_origins_and_non_placeholder_secrets() {
    let base = base_env();
    let parsed = Config::from_map(&base).expect("base config should be valid");
    assert_eq!(parsed.app_url, "https://gameeval.example.test");
    assert!(parsed.is_public_production());

    let mut http_prod = base.clone();
    http_prod.insert(
        "APP_URL".to_owned(),
        "http://gameeval.example.test".to_owned(),
    );
    assert!(Config::from_map(&http_prod).is_err());

    let mut with_path = base.clone();
    with_path.insert(
        "APP_URL".to_owned(),
        "https://gameeval.example.test/path".to_owned(),
    );
    assert!(Config::from_map(&with_path).is_err());

    let mut placeholder_secret = base.clone();
    placeholder_secret.insert(
        "AUTH_SECRET".to_owned(),
        "replace-with-independent-random-hex".to_owned(),
    );
    assert!(Config::from_map(&placeholder_secret).is_err());

    let mut empty_db = base;
    empty_db.insert("DATABASE_URL".to_owned(), String::new());
    assert!(Config::from_map(&empty_db).is_err());
}

#[test]
fn permits_explicit_ssh_only_production_origin_and_rejects_non_loopback_http() {
    let mut ssh_ok = base_env();
    ssh_ok.insert("ACCESS_MODE".to_owned(), "ssh".to_owned());
    ssh_ok.insert("APP_URL".to_owned(), "http://127.0.0.1:3000".to_owned());
    let parsed = Config::from_map(&ssh_ok).expect("SSH loopback HTTP should succeed");
    assert_eq!(parsed.access_mode, AccessMode::Ssh);
    assert!(!parsed.is_public_production());

    let mut non_loopback = ssh_ok.clone();
    non_loopback.insert("APP_URL".to_owned(), "http://example.test:3000".to_owned());
    assert!(Config::from_map(&non_loopback).is_err());

    let mut https_ssh = ssh_ok;
    https_ssh.insert("APP_URL".to_owned(), "https://127.0.0.1:3000".to_owned());
    assert!(Config::from_map(&https_ssh).is_err());
}
