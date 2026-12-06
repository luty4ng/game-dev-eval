//! GameEval Studio Rust server and operator CLI entrypoint.
//!
//! Usage:
//! - `game-eval-studio-server` or `game-eval-studio-server serve`: run the HTTP server
//! - `game-eval-studio-server migrate`: run idempotent PostgreSQL migrations
//! - `game-eval-studio-server admin`: initialize the single first administrator from stdin JSON
//! - `game-eval-studio-server reset-password`: reset a user's password from stdin JSON
//! - `game-eval-studio-server healthcheck`: probe local `/health` endpoint for container healthchecks

use std::io::Read;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use serde::Deserialize;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tracing_subscriber::EnvFilter;

use game_eval_studio_server::config::Config;
use game_eval_studio_server::postgres::{initialize_administrator, migrate, recover_password};
use game_eval_studio_server::{build_app, connect_pool};

const MAX_STDIN_BYTES: usize = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AdminInitStdin {
    email: String,
    name: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordResetStdin {
    email: String,
    password: String,
}

fn read_stdin_json<T: for<'de> Deserialize<'de>>() -> Result<T, String> {
    let mut raw = Vec::new();
    let stdin = std::io::stdin();
    let mut handle = stdin.take((MAX_STDIN_BYTES + 1) as u64);
    handle
        .read_to_end(&mut raw)
        .map_err(|_| "读取标准输入失败".to_owned())?;
    if raw.len() > MAX_STDIN_BYTES {
        return Err("输入过长".to_owned());
    }
    serde_json::from_slice(&raw).map_err(|_| "输入格式不正确".to_owned())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let is_json = std::env::var("LOG_FORMAT").is_ok_and(|v| v.eq_ignore_ascii_case("json"));
    if is_json {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .init();
    } else {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .compact()
            .init();
    }
}

async fn run_healthcheck() -> ExitCode {
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let addr = format!("127.0.0.1:{port}");
    let probe = async {
        let mut stream = TcpStream::connect(&addr).await.ok()?;
        let req =
            format!("GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await.ok()?;
        let mut response = Vec::with_capacity(256);
        stream.read_to_end(&mut response).await.ok()?;
        let text = String::from_utf8_lossy(&response);
        if text.starts_with("HTTP/1.1 200") || text.starts_with("HTTP/1.0 200") {
            Some(())
        } else {
            None
        }
    };

    match tokio::time::timeout(Duration::from_secs(4), probe).await {
        Ok(Some(())) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

async fn run_serve() -> ExitCode {
    init_tracing();
    let mut config = match Config::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            tracing::error!(error = %err, "configuration validation failed");
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };

    // Default to serving `./dist` when present and STATIC_ROOT wasn't explicitly cleared.
    if config.static_root.is_none()
        && std::env::var("STATIC_ROOT").is_err()
        && PathBuf::from("dist/index.html").is_file()
    {
        config.static_root = Some(PathBuf::from("dist"));
    }

    let pool = match connect_pool(&config.database_url, config.db_max_connections).await {
        Ok(pool) => pool,
        Err(err) => {
            tracing::error!(error = %err, "failed to connect to PostgreSQL");
            return ExitCode::FAILURE;
        }
    };

    let router = match build_app(pool.clone(), &config) {
        Ok(router) => router,
        Err(err) => {
            tracing::error!(error = %err, "failed to build application router");
            return ExitCode::FAILURE;
        }
    };

    let bind_addr = format!("{}:{}", config.host, config.port);
    let listener = match TcpListener::bind(&bind_addr).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!(addr = %bind_addr, error = %err, "failed to bind TCP listener");
            return ExitCode::FAILURE;
        }
    };

    tracing::info!(
        addr = %bind_addr,
        public_origin = %config.app_url,
        public_production = config.is_public_production(),
        static_root = ?config.static_root,
        "GameEval Studio Rust server listening"
    );
    println!("GameEval Studio listening on port {}", config.port);

    let server_result = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await;

    pool.close().await;

    match server_result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "server terminated with error");
            ExitCode::FAILURE
        }
    }
}

async fn run_manage(command: &str) -> ExitCode {
    let Ok(config) = Config::from_env() else {
        eprintln!("管理命令失败，请检查配置、输入格式、数据库连接及管理员是否已存在。");
        return ExitCode::FAILURE;
    };
    let Ok(pool) = connect_pool(&config.database_url, 5).await else {
        eprintln!("管理命令失败，请检查配置、输入格式、数据库连接及管理员是否已存在。");
        return ExitCode::FAILURE;
    };

    let result = match command {
        "migrate" => migrate(&pool)
            .await
            .map(|()| println!("数据库迁移完成"))
            .map_err(|_| ()),
        "admin" => match read_stdin_json::<AdminInitStdin>() {
            Ok(input) => {
                initialize_administrator(&pool, &input.email, &input.name, &input.password)
                    .await
                    .map(|_| println!("首个管理员创建完成"))
                    .map_err(|_| ())
            }
            Err(_) => Err(()),
        },
        "reset-password" => match read_stdin_json::<PasswordResetStdin>() {
            Ok(input) => recover_password(&pool, &input.email, &input.password)
                .await
                .map(|()| println!("密码已重置，全部登录会话已撤销"))
                .map_err(|_| ()),
            Err(_) => Err(()),
        },
        _ => Err(()),
    };

    pool.close().await;

    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        eprintln!("管理命令失败，请检查配置、输入格式、数据库连接及管理员是否已存在。");
        ExitCode::FAILURE
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received, draining connections");
}

#[tokio::main]
async fn main() -> ExitCode {
    let command = std::env::args().nth(1);
    match command.as_deref() {
        None | Some("serve") => run_serve().await,
        Some("healthcheck") => run_healthcheck().await,
        Some(cmd @ ("migrate" | "admin" | "reset-password")) => run_manage(cmd).await,
        Some(_) => {
            eprintln!("管理命令失败，请检查配置、输入格式、数据库连接及管理员是否已存在。");
            ExitCode::FAILURE
        }
    }
}
