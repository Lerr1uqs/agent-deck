use crate::{live_session, session::Status};
use serde::Deserialize;
use serde_json::json;
use std::{env, io, os::unix::process::CommandExt, path::PathBuf, process::Command};

#[derive(Deserialize)]
struct HookInput {
    session_id: String,
    cwd: Option<PathBuf>,
    hook_event_name: String,
    session_title: Option<String>,
    prompt: Option<String>,
    notification_type: Option<String>,
    tool_name: Option<String>,
    source: Option<String>,
    agent_id: Option<String>,
}

const CLAUDE_HOOKS: &[(&str, &str)] = &[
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

const CLI_HOOKS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PermissionRequest",
    "PostToolUse",
    "Stop",
    "Interrupt",
    "SessionEnd",
];
const TRAE_HOOKS: &[&str] = &["Notification", "PostToolUseFailure"];

#[derive(Clone, Copy)]
pub enum Agent {
    Claude,
    Codex,
    Trae,
}

impl Agent {
    /// 提供 Web 看板上稳定的工具名称。
    fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Trae => "TRAE CLI",
        }
    }
}

/// 为单次启动注入 hooks；路径与二进制参数分别按 shell 和配置格式转义。
pub fn launch(agent: Agent, args: Vec<String>) -> io::Result<()> {
    let binary = env::current_exe()?;
    let escaped = binary.to_string_lossy().replace('\'', "'\"'\"'");
    let (name, hook) = match agent {
        Agent::Claude => ("claude", "claude-hook"),
        Agent::Codex => ("codex", "codex-hook"),
        Agent::Trae => ("traecli", "trae-hook"),
    };
    let command = format!("'{escaped}' {hook}");
    let mut cli = Command::new(name);

    match agent {
        Agent::Claude => {
            let hooks: serde_json::Map<_, _> = CLAUDE_HOOKS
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
            if let Some(title) = live_session::title_from_args(&args) {
                cli.env("AGENT_DECK_CLAUDE_TITLE", title);
            }
            cli.arg("--settings")
                .arg(json!({ "hooks": hooks }).to_string());
        }
        Agent::Codex | Agent::Trae => {
            let quoted = serde_json::to_string(&command)?;
            let extra = if matches!(agent, Agent::Trae) {
                TRAE_HOOKS
            } else {
                &[]
            };
            for event in CLI_HOOKS.iter().chain(extra) {
                cli.arg("-c").arg(format!(
                    "hooks.{event}=[{{hooks=[{{type=\"command\",command={quoted},timeout=3}}]}}]"
                ));
            }
        }
    }
    Err(cli.args(args).exec())
}

/// 归一化原生 hook 事件。子 agent 事件留在其所属的主会话中。
pub fn record(agent: Agent) -> io::Result<()> {
    let event: HookInput = serde_json::from_reader(io::stdin().lock())?;
    if matches!(agent, Agent::Codex) && event.agent_id.is_some() {
        return Ok(());
    }
    let previous = live_session::load(&event.session_id)?;
    let (status, detail) = match event.hook_event_name.as_str() {
        "SessionStart"
            if event.source.as_deref() == Some("compact")
                && previous
                    .as_ref()
                    .is_some_and(|session| session.status == Status::Running) =>
        {
            (Status::Running, "正在处理本轮任务。")
        }
        "SessionStart" => (Status::Ready, "已启动，等待输入。"),
        "UserPromptSubmit" => (Status::Running, "正在处理本轮任务。"),
        "PermissionRequest" => (Status::Attention, "正在等待工具授权。"),
        "PreToolUse" if event.tool_name.as_deref() == Some("AskUserQuestion") => {
            (Status::Attention, "正在等待你的回答。")
        }
        "Notification" if event.notification_type.as_deref() == Some("permission_prompt") => {
            (Status::Attention, "正在等待工具授权。")
        }
        "Notification"
            if matches!(
                event.notification_type.as_deref(),
                Some("elicitation_dialog" | "elicitation_url_dialog")
            ) =>
        {
            (Status::Attention, "正在等待你的输入。")
        }
        "PostToolUse" | "PostToolUseFailure"
            if previous
                .as_ref()
                .is_some_and(|s| s.status == Status::Attention) =>
        {
            (Status::Running, "正在继续作业。工具交互已结束。")
        }
        "Interrupt" => (Status::Finished, "本轮已中断。"),
        "Stop" => (Status::Finished, "本轮已结束。"),
        "StopFailure" => (Status::Attention, "本轮遇到错误，请查看终端。"),
        "SessionEnd" => (Status::Exited, "会话已结束。"),
        _ => return Ok(()),
    };
    let tool = agent.label();
    let detail = format!("{tool} {detail}");
    let name = event
        .session_title
        .filter(|title| !title.is_empty())
        .or_else(|| {
            if matches!(agent, Agent::Claude)
                && (event.hook_event_name == "SessionStart" || previous.is_none())
            {
                env::var("AGENT_DECK_CLAUDE_TITLE").ok()
            } else {
                None
            }
        });
    let suggested_title = if event.hook_event_name == "UserPromptSubmit" {
        event.prompt
    } else {
        None
    };
    live_session::record(
        live_session::Update {
            id: event.session_id,
            cwd: event.cwd.map_or_else(env::current_dir, Ok)?,
            name,
            suggested_title,
            tool,
            status,
            detail: &detail,
        },
        previous,
    )
}
