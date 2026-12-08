use crate::session::{Status, now};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, ErrorKind},
    path::PathBuf,
};

#[derive(Serialize, Deserialize)]
pub struct LiveSession {
    pub id: String,
    pub title: String,
    tool: String,
    project: String,
    pub status: Status,
    updated_at: u64,
    pub zellij_session: Option<String>,
    pub pane: Option<String>,
    detail: String,
    #[serde(default)]
    notifications: Vec<SessionNotification>,
}

#[derive(Serialize, Deserialize)]
struct SessionNotification {
    sequence: u64,
    status: Status,
    title: String,
    detail: String,
    created_at: u64,
}

pub struct Update<'a> {
    pub id: String,
    pub cwd: PathBuf,
    pub name: Option<String>,
    pub suggested_title: Option<String>,
    pub tool: &'static str,
    pub status: Status,
    pub detail: &'a str,
}

/// 读取已有快照，首次收到会话事件时返回空值。
pub fn load(id: &str) -> io::Result<Option<LiveSession>> {
    match fs::read(session_path(id)?) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// 统一落盘 agent 元数据，供看板和终端定位共用。
pub fn record(event: Update<'_>, previous: Option<LiveSession>) -> io::Result<()> {
    let path = session_path(&event.id)?;
    let project = event
        .cwd
        .file_name()
        .unwrap_or(event.cwd.as_os_str())
        .to_string_lossy()
        .into_owned();
    let previous_status = previous.as_ref().map(|session| session.status);
    let (saved_title, mut notifications) = previous
        .map(|session| {
            // 老快照也用项目名占位，可以在下一条用户输入时获得标题。
            let title = (session.title != session.project).then_some(session.title);
            (title, session.notifications)
        })
        .unwrap_or_default();
    let title = event
        .name
        .filter(|name| !name.trim().is_empty())
        .or(saved_title)
        .or_else(|| event.suggested_title.as_deref().and_then(short_title))
        .unwrap_or_else(|| project.clone());
    let updated_at = now();

    // 仅保存进入需关注状态的事件，轮询期间短暂出现的提示也能查看。
    if matches!(event.status, Status::Attention | Status::Finished)
        && previous_status != Some(event.status)
    {
        const RECENT_NOTIFICATIONS: usize = 8;
        let sequence = notifications.last().map_or(1, |last| last.sequence + 1);
        if notifications.len() == RECENT_NOTIFICATIONS {
            notifications.remove(0);
        }
        notifications.push(SessionNotification {
            sequence,
            status: event.status,
            title: title.clone(),
            detail: event.detail.into(),
            created_at: updated_at,
        });
    }
    let session = LiveSession {
        id: event.id,
        title,
        tool: event.tool.into(),
        project,
        status: event.status,
        detail: event.detail.into(),
        updated_at,
        zellij_session: env::var("ZELLIJ_SESSION_NAME").ok(),
        pane: env::var("ZELLIJ_PANE_ID").ok().map(|id| {
            if id.starts_with("terminal_") {
                id
            } else {
                format!("terminal_{id}")
            }
        }),
        notifications,
    };
    // 原子替换快照，让轮询始终读到完整 JSON。
    fs::create_dir_all(state_dir()?)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, serde_json::to_vec(&session)?)?;
    fs::rename(temporary, path)
}

/// 用首个非空行生成短标题，保持中文和其他 Unicode 字符完整。
fn short_title(input: &str) -> Option<String> {
    const TITLE_LIMIT: usize = 44;
    let line = input.lines().map(str::trim).find(|line| !line.is_empty())?;
    let mut characters = line.chars().filter(|value| !value.is_control());
    let mut title: String = characters.by_ref().take(TITLE_LIMIT).collect();
    if characters.next().is_some() {
        title.push('…');
    }
    (!title.is_empty()).then_some(title)
}

/// 在 agent 初始化前保留命令行提供的会话标题。
pub fn title_from_args(args: &[String]) -> Option<&str> {
    args.windows(2)
        .find(|pair| pair[0] == "--name" || pair[0] == "-n")
        .map(|pair| pair[1].as_str())
        .or_else(|| args.iter().find_map(|arg| arg.strip_prefix("--name=")))
}

/// 返回所有受管会话，尚未启动 agent 时返回空列表。
pub fn list() -> io::Result<Vec<LiveSession>> {
    let entries = match fs::read_dir(state_dir()?) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut sessions = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            sessions.push(serde_json::from_slice(&fs::read(path)?)?);
        }
    }
    Ok(sessions)
}

/// 根据有效会话 ID 查找此前由 hook 注册的会话。
pub fn find(id: &str) -> io::Result<LiveSession> {
    load(id)?.ok_or_else(|| io::Error::new(ErrorKind::NotFound, "未找到会话"))
}

/// 会话 ID 会成为文件名，接受各工具的 UUID 或短 ID。
fn session_path(id: &str) -> io::Result<PathBuf> {
    if id.is_empty()
        || id.len() > 96
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(io::Error::new(ErrorKind::InvalidInput, "无效的会话 ID"));
    }
    Ok(state_dir()?.join(format!("{id}.json")))
}

/// 尊重 XDG 状态目录，并允许隔离演示或测试环境。
pub fn state_dir() -> io::Result<PathBuf> {
    env::var_os("AGENT_DECK_STATE_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("XDG_STATE_HOME")
                .map(|path| PathBuf::from(path).join("agent-deck/sessions"))
        })
        .or_else(|| {
            env::var_os("HOME")
                .map(|path| PathBuf::from(path).join(".local/state/agent-deck/sessions"))
        })
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "找不到本地状态目录"))
}
