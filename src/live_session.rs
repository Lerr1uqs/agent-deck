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
pub fn record(
    id: String,
    cwd: PathBuf,
    title: Option<String>,
    tool: &str,
    status: Status,
    detail: &str,
) -> io::Result<()> {
    let path = session_path(&id)?;
    let project = cwd
        .file_name()
        .unwrap_or(cwd.as_os_str())
        .to_string_lossy()
        .into_owned();
    let session = LiveSession {
        id,
        title: title.unwrap_or_else(|| project.clone()),
        tool: tool.into(),
        project,
        status,
        detail: detail.into(),
        updated_at: now(),
        zellij_session: env::var("ZELLIJ_SESSION_NAME").ok(),
        pane: env::var("ZELLIJ_PANE_ID").ok().map(|id| {
            if id.starts_with("terminal_") {
                id
            } else {
                format!("terminal_{id}")
            }
        }),
    };
    // 原子替换快照，让轮询始终读到完整 JSON。
    fs::create_dir_all(state_dir()?)?;
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, serde_json::to_vec(&session)?)?;
    fs::rename(temporary, path)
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

/// 会话 ID 会成为文件名，在此验证 UUID 形状。
fn session_path(id: &str) -> io::Result<PathBuf> {
    if id.len() != 36
        || !id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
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
