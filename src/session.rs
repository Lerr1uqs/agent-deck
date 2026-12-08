use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Attention,
    Running,
    Ready,
    Finished,
    Exited,
}

#[derive(Clone, Serialize)]
pub struct Session {
    pub id: u32,
    pub title: &'static str,
    pub tool: &'static str,
    pub project: &'static str,
    pub status: Status,
    pub updated_at: u64,
    pub zellij_session: &'static str,
    pub pane: &'static str,
    pub detail: &'static str,
    pub approval: Option<&'static str>,
    pub output: &'static str,
}

impl Session {
    /// 只有实际挂起了模拟审批的会话才可以从待处理进入作业中。
    pub fn approve(&mut self) -> bool {
        if self.status != Status::Attention || self.approval.is_none() {
            return false;
        }
        self.status = Status::Running;
        self.updated_at = now();
        self.detail = "审批已通过，正在继续执行。";
        self.approval = None;
        self.output = "$ pnpm vitest run src/auth\nApproval granted\nRunning auth test suite…";
        true
    }
}

/// 统一使用 Unix 时间戳，浏览器按本地时区展示。
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// 构造可复现的工作场景，每次启动 Demo 都从这组会话开始。
pub fn demo_sessions() -> Vec<Session> {
    use Status::{Attention, Exited, Finished, Running};
    let now = now();
    vec![
        Session {
            id: 1,
            title: "重构登录与权限校验",
            tool: "Claude Code",
            project: "atlas-web",
            status: Attention,
            updated_at: now - 24,
            zellij_session: "atlas-web",
            pane: "terminal_4",
            detail: "Claude Code 正在等待你确认是否执行测试命令。",
            approval: Some("pnpm vitest run src/auth"),
            output: "$ claude\n已完成权限校验重构。\n等待确认：pnpm vitest run src/auth",
        },
        Session {
            id: 2,
            title: "确认事件协议字段",
            tool: "OpenCode",
            project: "event-gateway",
            status: Attention,
            updated_at: now - 62,
            zellij_session: "gateway",
            pane: "terminal_2",
            detail: "OpenCode 需要你确认事件协议是否保留旧版 source 字段。",
            approval: None,
            output: "$ opencode\n需要你的输入：是否保留旧版 source 字段？",
        },
        Session {
            id: 3,
            title: "实现会话状态聚合",
            tool: "Codex",
            project: "agent-deck",
            status: Running,
            updated_at: now - 15,
            zellij_session: "agent-deck",
            pane: "terminal_1",
            detail: "正在实现会话事件聚合与更新逻辑。",
            approval: None,
            output: "$ codex\nUpdating session event reducer…",
        },
        Session {
            id: 4,
            title: "排查 API 延迟回归",
            tool: "Claude Code",
            project: "atlas-api",
            status: Running,
            updated_at: now - 83,
            zellij_session: "atlas-api",
            pane: "terminal_3",
            detail: "正在检查接口性能日志和近期变更。",
            approval: None,
            output: "$ claude\nComparing request latency across builds…",
        },
        Session {
            id: 5,
            title: "补齐导出流程测试",
            tool: "Codex",
            project: "reporting",
            status: Running,
            updated_at: now - 120,
            zellij_session: "reporting",
            pane: "terminal_5",
            detail: "正在运行导出流程的回归测试。",
            approval: None,
            output: "$ codex\nRunning export tests…",
        },
        Session {
            id: 6,
            title: "更新开发环境文档",
            tool: "Codex",
            project: "platform",
            status: Finished,
            updated_at: now - 250,
            zellij_session: "platform",
            pane: "terminal_2",
            detail: "本轮已结束，开发环境文档已更新，等待你查看。",
            approval: None,
            output: "$ codex\nUpdated docs/development.md.\nReady for review.",
        },
        Session {
            id: 7,
            title: "整理图标资源目录",
            tool: "OpenCode",
            project: "design-system",
            status: Exited,
            updated_at: now - 530,
            zellij_session: "design",
            pane: "terminal_1",
            detail: "CLI 进程已正常退出。",
            approval: None,
            output: "$ opencode\nCompleted.\nProcess exited with code 0.",
        },
    ]
}
