# 内嵌 Zellij 终端并接入 Pi

每个 agent 可以使用独立 Zellij session。选中真实会话时，Deck 右侧通过本地反向代理展示该 session 的官方 Web 客户端。Pi 启动器加载扩展并上报会话及作业状态。

## 设计

Rust 在独立的回环端口转发官方 Zellij Web 的 HTTP 与 WebSocket。该端口的页面只允许 Deck 嵌入，沿用 Zellij 登录、cookie 和会话共享。React 右侧按选中的 Zellij session 显示终端。Pi 的扩展仅为此次启动加载，上报会话元数据及状态；与 Claude 共用快照存储。
