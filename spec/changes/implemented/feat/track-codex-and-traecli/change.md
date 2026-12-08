# 接入 Codex 和 TRAE CLI

把 Codex CLI 与 TRAE CLI 2.0 加入真实会话看板，与 Pi 和 Claude Code 复用标题、作业状态、通知及 Zellij 定位。

启动器通过临时 CLI 配置传入生命周期 hooks。CLI 负责登录、审批及 hook 信任。Rust 归一化钩子和标题；未暴露为 hook 的交互不会被推测为某种状态。
