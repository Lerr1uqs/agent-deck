import type { ExtensionAPI, ExtensionContext } from '@earendil-works/pi-coding-agent'

type Phase = 'ready' | 'running' | 'finished'

/** 将 Pi 生命周期映射成看板状态，传给 Rust 的载荷只包含会话元数据。 */
export default function agentDeck(pi: ExtensionAPI) {
  const binary = process.env.AGENT_DECK_BINARY
  if (!binary) return
  const executable = binary

  let phase: Phase = 'ready'
  let queue = Promise.resolve()

  // Pi 的对话框事件不等待监听器，串行提交快照以保留开关顺序。
  function report(ctx: ExtensionContext, status: Phase | 'attention' | 'exited') {
    const event = JSON.stringify({
      id: ctx.sessionManager.getSessionId(), cwd: ctx.cwd, status,
      title: ctx.sessionManager.getSessionName() || process.env.AGENT_DECK_PI_TITLE,
    })
    queue = queue.then(async () => {
      const result = await pi.exec(executable, ['pi-hook', event], { timeout: 2000 })
      if (result.code !== 0) console.error('Agent Deck: 无法保存 Pi 会话状态')
    }).catch(() => console.error('Agent Deck: 无法上报 Pi 会话状态'))
    return queue
  }

  pi.on('session_start', (_event, ctx) => report(ctx, phase = 'ready'))
  pi.on('agent_start', (_event, ctx) => report(ctx, phase = 'running'))
  pi.on('agent_settled', (_event, ctx) => report(ctx, phase = 'finished'))
  pi.on('ui_prompt_start', (_event, ctx) => report(ctx, 'attention'))
  pi.on('ui_prompt_end', (_event, ctx) => report(ctx, phase))
  pi.on('session_shutdown', (_event, ctx) => report(ctx, 'exited'))
}
