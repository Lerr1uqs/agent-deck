# Agent Deck

在一个看板查看并行 CLI 会话的状态与终端位置。Rust 处理会话事件和 Zellij 跳转，React + TypeScript 提供浏览器界面。

## 启动看板

在项目根目录运行以下命令，然后打开 [127.0.0.1:8787](http://127.0.0.1:8787)。

```sh
npm --prefix web ci
npm --prefix web run build
cargo run
```

## 接入 Claude Code

在项目目录的 Zellij pane 里运行：

```sh
./target/debug/agent-deck claude --name "我的任务"
```

要在其他项目开启 Claude，在相应目录运行同一个二进制的绝对路径。要接回已有对话，可在命令末尾加 `--resume`。启动器沿用 Claude Code 现有登录，并为该进程注册 hooks。真实会话视图每秒刷新一次。

点「切回 Zellij」会聚焦已连接客户端里的原 pane。浏览器保持打开，切回你的终端窗口即可继续交互。审批在 Claude Code 里处理。本机验证使用 Zellij 0.44.0。

## 接入 Pi

在项目根目录给 Pi 单独创建一个允许本机 Web 连接的 Zellij session，然后启动 Pi：

```sh
zellij attach -c pi-deck options --web-sharing on
./target/debug/agent-deck pi --name "Pi 测试"
```

启动器只为本次 Pi 进程加载 Deck 扩展，沿用原有登录和参数。扩展会上报启动、作业、等待输入、作业结束和退出事件。

## 接入 Codex 与 TRAE CLI

在各自的 Zellij session 中，从项目目录运行相应命令：

```sh
./target/debug/agent-deck codex
./target/debug/agent-deck traecli
```

Codex 与 TRAE CLI 的 hooks 随本次启动传入。首次使用时，在各自的 CLI 里通过 `/hooks` 检查并信任 Agent Deck hooks。TRAE CLI 需先完成官方登录，可运行 `traecli login` 或使用首次启动时的登录界面。

## 自动标题与通知

四种工具都可以省略 `--name`。会话先显示项目名，收到第一条有效指令后，用首行生成最多 44 字的标题。已有的显式会话名优先。

进入「待处理」或「本轮结束」后，事件会出现在 Deck 右上角的「通知」。点击通知能选中对应会话。桌面通知可在面板中单独开启，需要 Deck 页面保持打开并获得浏览器授权。

## 在 Deck 里使用终端

在 [本机看板](http://127.0.0.1:8787) 左侧选中会话，右侧会通过本机 `127.0.0.1:8789` 代理加载官方 Zellij 终端。每个 agent 使用独立的 Zellij session，切换左侧行即可切换终端。右侧的登录和输入都由 Zellij 处理。

点「在浏览器打开」会在新标签页进入该会话的 Zellij Web 客户端。如果本机 Web 服务还没启动，运行 `zellij web --start --daemonize --ip 127.0.0.1 --port 8082`。在目标 Zellij 会话里用 `Ctrl+O`、`S` 打开共享菜单，确认该会话已允许 Web 连接。默认键位下，用空格切换共享状态。未开启共享时，Web 客户端可能在登录后反复重连。

首次连接时，Zellij 会要求输入用 `zellij web --create-token` 生成的登录 token。打开 session 后，可以在 Web 客户端选中 Claude 所在的 pane。

本地状态位于 `${XDG_STATE_HOME:-~/.local/state}/agent-deck/sessions`，可用 `AGENT_DECK_STATE_DIR` 为看板和启动器指定同一个替代目录。快照保存会话标题、项目、状态、近期通知及 Zellij 地址。自动标题取自首条提示的短摘录，完整提示和终端输出不会写入看板快照。Rust 服务仅监听本地回环地址。

## 演示数据

点右上角「查看演示」，可以用模拟审批和终端预览走一遍流程。演示数据重启后复位。

## Specify

运行 `specify status` 查看会话接入和 Zellij Web 终端的变更状态。
