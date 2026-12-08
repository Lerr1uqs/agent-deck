mod hooks;
mod live_session;
mod pi;
mod session;
mod terminal_proxy;
mod zellij;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use hooks::Agent;
use session::Session;
use std::{
    env,
    sync::{Arc, Mutex},
};
use tower_http::services::ServeDir;

type Sessions = Arc<Mutex<Vec<Session>>>;

/// 在本机提供 React 构建产物和同源 API，开发时也可单独运行 API。
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("claude") => return hooks::launch(Agent::Claude, args.collect()),
        Some("codex") => return hooks::launch(Agent::Codex, args.collect()),
        Some("traecli") => return hooks::launch(Agent::Trae, args.collect()),
        Some("pi") => return pi::launch(args.collect()),
        Some("pi-hook") => {
            let payload = args.next().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "缺少 Pi 事件")
            })?;
            return pi::record(&payload);
        }
        Some("claude-hook") => return record_hook(Agent::Claude),
        Some("codex-hook") => return record_hook(Agent::Codex),
        Some("trae-hook") => return record_hook(Agent::Trae),
        None => {}
        Some(command) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("未知命令：{command}"),
            ));
        }
    }
    let app = Router::new()
        .route("/api/sessions", get(list_sessions))
        .route("/api/sessions/{id}/approve", post(approve_session))
        .route("/api/live/sessions", get(list_live_sessions))
        .route("/api/live/sessions/{id}/focus", post(focus_live_session))
        .fallback_service(ServeDir::new("web/dist"))
        .with_state(Arc::new(Mutex::new(session::demo_sessions())));
    let port = std::env::var("AGENT_DECK_PORT").unwrap_or_else(|_| "8787".into());
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{port}")).await?;
    let terminal = tokio::net::TcpListener::bind(("127.0.0.1", terminal_proxy::PORT)).await?;
    println!("Agent Deck  http://{}", listener.local_addr()?);
    let terminal_router = terminal_proxy::router(listener.local_addr()?.port());
    tokio::try_join!(async { axum::serve(listener, app).await }, async {
        axum::serve(terminal, terminal_router).await
    },)?;
    Ok(())
}

/// 钩子只记录状态，失败时也不影响原工具的回合。
fn record_hook(agent: Agent) -> std::io::Result<()> {
    if let Err(error) = hooks::record(agent) {
        eprintln!("Agent Deck hook: {error}");
    }
    Ok(())
}

/// 读取受管工具最近一次保存的状态。
async fn list_live_sessions() -> Result<Json<Vec<live_session::LiveSession>>, StatusCode> {
    live_session::list()
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

/// 仅按受管会话的 ID 聚焦 pane，浏览器不提供命令或终端地址。
async fn focus_live_session(
    Path(id): Path<String>,
    Json(_): Json<serde_json::Map<String, serde_json::Value>>,
) -> Result<StatusCode, (StatusCode, &'static str)> {
    let session = live_session::find(&id).map_err(|_| (StatusCode::NOT_FOUND, "未找到会话。"))?;
    tokio::task::spawn_blocking(move || zellij::focus(&session))
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "切换工作未完成。"))?
        .map_err(|error| (StatusCode::CONFLICT, error))?;
    Ok(StatusCode::NO_CONTENT)
}

/// 返回会话快照，供看板按状态过滤和排序。
async fn list_sessions(State(sessions): State<Sessions>) -> Json<Vec<Session>> {
    Json(sessions.lock().unwrap().clone())
}

/// 在同一次加锁中查找和更新会话，返回更新后的记录。
async fn approve_session(
    State(sessions): State<Sessions>,
    Path(id): Path<u32>,
) -> Result<Json<Session>, StatusCode> {
    let mut sessions = sessions.lock().unwrap();
    let session = sessions
        .iter_mut()
        .find(|session| session.id == id)
        .ok_or(StatusCode::NOT_FOUND)?;
    if !session.approve() {
        return Err(StatusCode::CONFLICT);
    }
    Ok(Json(session.clone()))
}
