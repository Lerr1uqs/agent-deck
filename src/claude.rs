use crate::{live_session, session::Status};
use serde::Deserialize;
use serde_json::json;
use std::{env, io, os::unix::process::CommandExt, path::PathBuf, process::Command};

#[derive(Deserialize)]
struct HookInput {
    session_id: String,
    cwd: PathBuf,
    hook_event_name: String,
    session_title: Option<String>,
    notification_type: Option<String>,
    tool_name: Option<String>,
    source: Option<String>,
}

const HOOKS: &[(&str, &str)] = &[
    ("SessionStart", ""),
    ("UserPromptSubmit", ""),
    ("PermissionRequest", ""),
    ("PreToolUse", "AskUserQuestion"),
    ("PostToolUse", ""),
    ("PostToolUseFailure", ""),
    (
        "Notification",
        "permission_prompt|elicitation_dialog|elicitation_url_dialog",
    ),
    ("Stop", ""),
    ("StopFailure", ""),
    ("SessionEnd", ""),
];

/// 只给本次 Claude 进程添加 hooks，原样透传会话参数并保留终端信号。
pub fn launch(args: Vec<String>) -> io::Result<()> {
    let binary = env::current_exe()?;
    let escaped = binary.to_string_lossy().replace('\'', "'\"'\"'");
    let command = format!("'{escaped}' claude-hook");
    let hooks: serde_json::Map<_, _> = HOOKS
        .iter()
        .map(|(event, matcher)| {
            (
                event.to_string(),
                json!([{
                    "matcher": matcher,
                    "hooks": [{ "type": "command", "command": command, "timeout": 3 }]
                }]),
            )
        })
        .collect();
    let title = live_session::title_from_args(&args);
    let mut claude = Command::new("claude");
    if let Some(title) = title {
        claude.env("AGENT_DECK_CLAUDE_TITLE", title);
    }
    Err(claude
        .arg("--settings")
        .arg(json!({ "hooks": hooks }).to_string())
        .args(args)
        .exec())
}

/// 读取白名单字段并保存会话快照。上报失败只写标准错误，Claude 的 hook 始终正常结束。
pub fn record() -> io::Result<()> {
    let event: HookInput = serde_json::from_reader(io::stdin().lock())?;
    let previous = live_session::load(&event.session_id)?;
    let (status, detail) = match event.hook_event_name.as_str() {
        "SessionStart"
            if event.source.as_deref() == Some("compact")
                && previous
                    .as_ref()
                    .is_some_and(|session| session.status == Status::Running) =>
        {
            (Status::Running, "Claude Code 正在处理本轮任务。")
        }
        "SessionStart" => (Status::Ready, "Claude Code 已启动，等待输入。"),
        "UserPromptSubmit" => (Status::Running, "Claude Code 正在处理本轮任务。"),
        "PermissionRequest" => (Status::Attention, "Claude Code 正在等待工具授权。"),
        "PreToolUse" if event.tool_name.as_deref() == Some("AskUserQuestion") => {
            (Status::Attention, "Claude Code 正在等待你的回答。")
        }
        "Notification" if event.notification_type.as_deref() == Some("permission_prompt") => {
            (Status::Attention, "Claude Code 正在等待工具授权。")
        }
        "Notification"
            if matches!(
                event.notification_type.as_deref(),
                Some("elicitation_dialog" | "elicitation_url_dialog")
            ) =>
        {
            (Status::Attention, "Claude Code 正在等待你的输入。")
        }
        "PostToolUse" | "PostToolUseFailure"
            if previous
                .as_ref()
                .is_some_and(|s| s.status == Status::Attention) =>
        {
            (
                Status::Running,
                "工具交互已结束，Claude Code 正在继续作业。",
            )
        }
        "Stop" => (Status::Finished, "Claude Code 本轮已结束。"),
        "StopFailure" => (Status::Attention, "Claude Code 本轮遇到错误，请查看终端。"),
        "SessionEnd" => (Status::Exited, "Claude Code 会话已结束。"),
        _ => return Ok(()),
    };
    let title = event
        .session_title
        .filter(|title| !title.is_empty())
        .or_else(|| previous.map(|session| session.title))
        .or_else(|| {
            env::var("AGENT_DECK_CLAUDE_TITLE")
                .ok()
                .filter(|title| !title.is_empty())
        });
    live_session::record(
        event.session_id,
        event.cwd,
        title,
        "Claude Code",
        status,
        detail,
    )
}
