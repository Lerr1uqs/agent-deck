# 接入真实 Claude Code 会话

用户需要查看真实 Claude Code 的实时状态，并从看板返回对应 Zellij pane。沿用用户既有登录及 Claude Code 授权流程。

## 设计

用 agent-deck claude 启动原版 Claude CLI，通过进程级 settings 注册只上报元数据的 hooks。Rust 按 Claude 会话 ID 保存本地快照，浏览器定时刷新。真实会话是默认视图，原有演示环境可切换。真实会话的跳转只作用于已有 Zellij 客户端与活动 pane，审批由 Claude CLI 本身处理。
