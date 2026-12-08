use crate::{live_session::LiveSession, session::Status};
use serde::Deserialize;
use std::process::Command;

#[derive(Deserialize)]
struct Pane {
    id: u32,
    tab_id: u32,
    is_plugin: bool,
    exited: bool,
}

/// 验证目标仍在运行，再把已连接的 Zellij 客户端定位到原 pane。
pub fn focus(session: &LiveSession) -> Result<(), &'static str> {
    if session.status == Status::Exited {
        return Err("会话已退出。");
    }
    let (Some(name), Some(pane)) = (&session.zellij_session, &session.pane) else {
        return Err("请在 Zellij 内启动此会话。");
    };
    let Some(pane_id) = pane
        .strip_prefix("terminal_")
        .and_then(|id| id.parse::<u32>().ok())
    else {
        return Err("无效的 Zellij pane 地址。");
    };
    let run = |args: &[&str]| {
        Command::new("zellij")
            .args(["--session", name, "action"])
            .args(args)
            .output()
    };
    let panes = run(&["list-panes", "--json"]).map_err(|_| "无法启动 Zellij。")?;
    if !panes.status.success() {
        return Err("Zellij session 当前未运行。");
    }
    let panes: Vec<Pane> =
        serde_json::from_slice(&panes.stdout).map_err(|_| "无法读取 Zellij pane 列表。")?;
    let target = panes
        .iter()
        .find(|item| item.id == pane_id && !item.is_plugin && !item.exited)
        .ok_or("原 Zellij pane 已关闭。")?;
    let focused = || {
        let clients = run(&["list-clients"]).map_err(|_| "无法查询 Zellij 客户端。")?;
        let output = String::from_utf8_lossy(&clients.stdout);
        let mut clients = output.lines().skip(1).peekable();
        if clients.peek().is_none() {
            return Err("请先在终端连接该 Zellij session。");
        }
        Ok(clients.any(|line| line.split_whitespace().nth(1) == Some(pane)))
    };
    if focused()? {
        return Ok(());
    }
    // 0.44.0 的 switch-session 对当前 session 不切换焦点。新版可按 ID 聚焦，
    // 旧版先切到目标 tab，再逐个聚焦 pane，用客户端状态确认结果。
    if run(&["focus-pane-id", pane]).is_ok_and(|output| output.status.success()) && focused()? {
        return Ok(());
    }
    let tab = target.tab_id.to_string();
    let switched = run(&["go-to-tab-by-id", &tab]).map_err(|_| "无法切换 Zellij tab。")?;
    if !switched.status.success() {
        return Err("无法切换 Zellij tab。");
    }
    for _ in panes.iter().filter(|item| item.tab_id == target.tab_id) {
        if focused()? {
            return Ok(());
        }
        run(&["focus-next-pane"]).map_err(|_| "无法切换 Zellij pane。")?;
    }
    focused()?.then_some(()).ok_or("无法聚焦原 Zellij pane。")
}
