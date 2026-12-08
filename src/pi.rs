use crate::{live_session, session::Status};
use serde::Deserialize;
use std::{env, fs, io, os::unix::process::CommandExt, path::PathBuf, process::Command};

#[derive(Deserialize)]
struct Event {
    id: String,
    cwd: PathBuf,
    title: Option<String>,
    suggested_title: Option<String>,
    status: Status,
}

/// 给本次 Pi 进程加载扩展，沿用既有登录、配置和启动参数。
pub fn launch(args: Vec<String>) -> io::Result<()> {
    let dir = live_session::state_dir()?;
    fs::create_dir_all(&dir)?;
    let extension = dir.join("agent-deck-pi.ts");
    let temporary = extension.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, include_str!("../extensions/pi.ts"))?;
    fs::rename(temporary, &extension)?;

    let mut pi = Command::new("pi");
    if let Some(title) = live_session::title_from_args(&args) {
        pi.env("AGENT_DECK_PI_TITLE", title);
    }
    Err(pi
        .env("AGENT_DECK_BINARY", env::current_exe()?)
        .arg("--extension")
        .arg(extension)
        .args(args)
        .exec())
}

/// 校验 Pi 扩展提供的元数据，再写入共用会话快照。
pub fn record(payload: &str) -> io::Result<()> {
    let event: Event = serde_json::from_str(payload)?;
    let detail = match event.status {
        Status::Ready => "Pi 已启动，等待输入。",
        Status::Running => "Pi 正在处理本轮任务。",
        Status::Attention => "Pi 正在等待你的输入。",
        Status::Finished => "Pi 本轮已结束。",
        Status::Exited => "Pi 会话已结束。",
    };
    let previous = live_session::load(&event.id)?;
    live_session::record(
        live_session::Update {
            id: event.id,
            cwd: event.cwd,
            name: event.title,
            suggested_title: event.suggested_title,
            tool: "Pi",
            status: event.status,
            detail,
        },
        previous,
    )
}
