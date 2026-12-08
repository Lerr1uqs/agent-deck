import { useEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import '@fontsource-variable/noto-sans-sc'
import { ResizeHandle } from './ResizeHandle'
import { SessionNotifications } from './SessionNotifications'
import type { SessionNotice } from './SessionNotifications'
import {
  Activity, ArrowUpRight, Bell, CircleCheck, CircleDot, Code2, Command, Folder, Orbit,
  Layers3, Search, SquareTerminal, X,
} from 'lucide-react'
import './style.css'

type Status = 'attention' | 'running' | 'ready' | 'finished' | 'exited'
type Session = {
  id: number | string; title: string; tool: string; project: string; status: Status;
  updated_at: number; zellij_session: string | null; pane: string | null; detail: string;
  approval?: string | null; output?: string;
  notifications?: SessionNotice[];
}
type Filter = 'all' | Status

const statuses = {
  attention: { label: '待处理', Icon: Bell },
  running: { label: '作业中', Icon: Activity },
  ready: { label: '待命', Icon: CircleDot },
  finished: { label: '本轮结束', Icon: CircleCheck },
  exited: { label: '已退出', Icon: CircleDot },
}
const priority: Status[] = ['attention', 'running', 'ready', 'finished', 'exited']

/** 会话和统计使用同一份服务端快照，审批返回后只替换目标会话。 */
function App() {
  const [demo, setDemo] = useState(() => new URLSearchParams(location.search).has('demo'))
  const [sessions, setSessions] = useState<Session[]>([])
  const [filter, setFilter] = useState<Filter>('all')
  const [query, setQuery] = useState('')
  const [selectedId, setSelectedId] = useState<Session['id']>()
  const [terminalOpen, setTerminalOpen] = useState(false)
  const [loading, setLoading] = useState(true)
  const [approving, setApproving] = useState(false)
  const [error, setError] = useState('')
  const [connectionError, setConnectionError] = useState('')
  const [focusMessage, setFocusMessage] = useState('')
  const [focusing, setFocusing] = useState(false)
  const dialog = useRef<HTMLDialogElement>(null)
  const search = useRef<HTMLInputElement>(null)
  const detail = useRef<HTMLDivElement>(null)

  // 真实会话每秒刷新一次，切换环境时停止当前轮询及请求。
  useEffect(() => {
    const controller = new AbortController()
    let timer: number | undefined
    async function refresh() {
      try {
        const response = await fetch(demo ? '/api/sessions' : '/api/live/sessions', {
          signal: controller.signal,
        })
        if (!response.ok) throw new Error()
        const next: Session[] = await response.json()
        if (!controller.signal.aborted) {
          setSessions(next)
          setConnectionError('')
        }
      } catch {
        if (!controller.signal.aborted) setConnectionError('无法读取会话，请确认 Agent Deck 正在运行。')
      } finally {
        if (!controller.signal.aborted) {
          setLoading(false)
          if (!demo) timer = window.setTimeout(refresh, 1000)
        }
      }
    }
    void refresh()
    return () => {
      controller.abort()
      window.clearTimeout(timer)
    }
  }, [demo])

  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === '/' && !(event.target instanceof HTMLInputElement) && !dialog.current?.open) {
        event.preventDefault()
        search.current?.focus()
      }
    }
    window.addEventListener('keydown', handleKey)
    return () => window.removeEventListener('keydown', handleKey)
  }, [])

  const counts = { all: sessions.length, attention: 0, running: 0, ready: 0, finished: 0, exited: 0 }
  for (const session of sessions) counts[session.status] += 1
  const term = query.trim().toLowerCase()
  const visible = sessions.filter(session => (
    (filter === 'all' || session.status === filter) &&
    [session.title, session.project, session.tool].some(value => value.toLowerCase().includes(term))
  )).sort((a, b) => priority.indexOf(a.status) - priority.indexOf(b.status) || b.updated_at - a.updated_at)
  const selected = visible.find(session => session.id === selectedId) ?? visible[0]
  // Zellij 官方客户端按 URL 路径选择 session，登录仍在该客户端完成。
  const zellijWebUrl = !demo && selected?.zellij_session && selected.status !== 'exited'
    ? `http://127.0.0.1:8082/${encodeURIComponent(selected.zellij_session)}`
    : undefined
  const embeddedTerminal = zellijWebUrl
    ? `http://127.0.0.1:8789${new URL(zellijWebUrl).pathname}`
    : undefined
  const liveWorkspace = !demo && sessions.some(session => session.zellij_session && session.status !== 'exited')

  // 使用原生 dialog 管理焦点与 Esc 关闭行为。
  useEffect(() => {
    if (terminalOpen && !dialog.current?.open) dialog.current?.showModal()
  }, [terminalOpen])

  /** 窄屏详情位于列表下方，选中会话后把详情带入视口。 */
  function selectSession(id: Session['id']) {
    setSelectedId(id)
    setFocusMessage('')
    if (window.matchMedia('(max-width: 800px)').matches) {
      detail.current?.scrollIntoView({ block: 'start' })
    }
  }

  /** 从通知跳转时恢复全部会话，避免原搜索条件隐藏目标。 */
  function openNotifiedSession(id: Session['id']) {
    setFilter('all')
    setQuery('')
    selectSession(id)
  }

  /** 切换环境时清空旧列表和状态，下一次请求加载对应的数据源。 */
  function toggleEnvironment() {
    setLoading(true)
    setSessions([])
    setFilter('all')
    setQuery('')
    setSelectedId(undefined)
    setError('')
    setConnectionError('')
    setFocusMessage('')
    setDemo(!demo)
  }

  /** 演示环境展示终端样例；真实环境请求 Zellij 聚焦已注册的 pane。 */
  async function openTerminal(session: Session) {
    if (demo) {
      setTerminalOpen(true)
      return
    }
    setFocusing(true)
    setFocusMessage('')
    setError('')
    try {
      const response = await fetch(`/api/live/sessions/${session.id}/focus`, {
        method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}',
      })
      if (!response.ok) throw new Error(await response.text())
      setFocusMessage('已定位原 pane，请切回你的 Zellij 窗口。')
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : '无法聚焦终端。')
    } finally {
      setFocusing(false)
    }
  }

  /** 审批操作由 Rust 校验，失败信息保留在看板上。 */
  async function approve(session: Session) {
    setApproving(true)
    setError('')
    try {
      const response = await fetch(`/api/sessions/${session.id}/approve`, { method: 'POST' })
      if (!response.ok) throw new Error()
      const updated: Session = await response.json()
      setSessions(previous => previous.map(item => item.id === updated.id ? updated : item))
    } catch {
      setError('模拟审批未成功，请重试。')
    } finally {
      setApproving(false)
    }
  }

  return (
    <div className={liveWorkspace ? 'app live-workspace' : 'app'}>
      <header className="topbar">
        <div className="brand"><span className="brand-icon"><Command size={21} /></span>Agent Deck</div>
        <div className="environment-controls">
          {!demo && !loading && <SessionNotifications sessions={sessions} onSelect={openNotifiedSession} />}
          <div className="environment"><span />{demo ? '演示环境' : '真实会话'}</div>
          <button className="environment-switch" onClick={toggleEnvironment}>
            {demo ? '返回真实会话' : '查看演示'}
          </button>
        </div>
      </header>
      <aside className="sidebar" aria-label="按状态筛选">
        <div className="nav-label">会话</div>
        {(['all', ...priority] as Filter[]).filter(key => !demo || key !== 'ready').map(key => {
          const { label, Icon } = key === 'all' ? { label: '全部会话', Icon: Layers3 } : statuses[key]
          return (
            <button key={key} className={filter === key ? 'nav-item active' : 'nav-item'}
              aria-pressed={filter === key} onClick={() => setFilter(key)}>
              <Icon size={17} /><span>{label}</span><small>{counts[key]}</small>
            </button>
          )
        })}
        <div className="sidebar-footer"><SquareTerminal size={17} /><span>Zellij 工作区</span></div>
      </aside>
      <main>
        <div className="intro">
          <h1>会话总览</h1>
          <p>查看并行 CLI 的进度，回到需要你处理的会话。</p>
        </div>
        <div className="stats">
          {(['all', 'attention', 'running', 'finished'] as Filter[]).map(key => {
            const { label, Icon } = key === 'all' ? { label: '全部会话', Icon: Layers3 } : statuses[key]
            return (
              <button className={`stat ${key} ${filter === key ? 'chosen' : ''}`} key={key}
                aria-pressed={filter === key} onClick={() => setFilter(key)}>
                <span className="stat-label"><span className="stat-icon"><Icon size={17} /></span>{label}</span>
                <strong>{counts[key]}</strong>
              </button>
            )
          })}
        </div>
        {(error || connectionError) && <p className="error" role="alert">{error || connectionError}</p>}
        <div className={embeddedTerminal ? 'workspace with-terminal' : 'workspace'}>
          <section id="session-list" className="panel list" aria-label="会话列表">
            <div className="list-toolbar">
              <h2>{filter === 'all' ? '全部会话' : statuses[filter].label}<small>{visible.length}</small></h2>
              <label className="search"><Search size={16} /><input ref={search} aria-label="搜索会话"
                placeholder="搜索会话…" value={query} onChange={event => setQuery(event.target.value)} />
                {query ? <button aria-label="清空搜索" onClick={() => setQuery('')}><X size={14} /></button> : <kbd>/</kbd>}
              </label>
            </div>
            <table>
              <thead><tr><th>会话 / 项目</th><th>状态</th><th className="when">更新</th></tr></thead>
              <tbody>{visible.map(session => (
                <tr key={session.id} className={selected?.id === session.id ? 'selected' : ''} onClick={() => selectSession(session.id)}>
                  <td><button className="session-select" aria-pressed={selected?.id === session.id} onClick={event => {
                    event.stopPropagation()
                    selectSession(session.id)
                  }}>
                    <ToolIcon tool={session.tool} />
                    <span><strong>{session.title}</strong><small>{session.tool} <b>·</b> {session.project}</small></span>
                  </button></td>
                  <td><Badge status={session.status} /></td>
                  <td className="when"><time dateTime={new Date(session.updated_at * 1000).toISOString()}>{formatTime(session.updated_at)}</time></td>
                </tr>
              ))}</tbody>
            </table>
            {visible.length === 0 && (
              !loading && !demo && sessions.length === 0 && !connectionError
                ? <div className="empty live-empty"><SquareTerminal size={25} /><strong>还没有受管会话</strong>
                    <p>在 Zellij pane 中启动 Pi、Claude Code、Codex 或 TRAE CLI。</p>
                    <code>./target/debug/agent-deck pi --name "我的任务"</code>
                  </div>
                : <p className="empty">{loading ? '正在载入会话…' : '没有匹配的会话'}</p>
            )}
          </section>
          {embeddedTerminal && <ResizeHandle dimension="width" />}
          <div ref={detail} className="right-pane">
            {embeddedTerminal && (
              <section className="panel embedded-terminal" aria-label="Zellij 终端">
                <div className="embedded-toolbar">
                  <h2><SquareTerminal size={17} />{selected?.zellij_session}</h2>
                  <a href={zellijWebUrl} target="_blank" rel="noopener noreferrer">在浏览器打开<ArrowUpRight size={15} /></a>
                </div>
                <iframe id="embedded-zellij-terminal" src={embeddedTerminal} title={`Zellij 终端 ${selected?.zellij_session}`} />
                <ResizeHandle dimension="height" />
              </section>
            )}
            <section className="panel detail" aria-label="会话详情">
              <div className="detail-heading"><h2>会话详情</h2><SquareTerminal size={17} /></div>
              {selected ? (
                <>
                  <div className="detail-title">
                    <ToolIcon tool={selected.tool} />
                    <div><h3>{selected.title}</h3><p>{selected.tool}</p></div>
                  </div>
                  <Badge status={selected.status} />
                  <dl>
                    <div><dt><Folder size={15} />项目</dt><dd>{selected.project}</dd></div>
                    <div><dt><Layers3 size={15} />Zellij session</dt><dd>{selected.zellij_session ?? '—'}</dd></div>
                    <div><dt><SquareTerminal size={15} />Pane</dt><dd>{selected.pane ?? '—'}</dd></div>
                  </dl>
                  <div className={`activity ${selected.status}`}>
                    <strong>{selected.approval ? '等待命令审批' : statuses[selected.status].label}</strong>
                    <p>{selected.detail}</p>
                    {selected.approval && <><code>{selected.approval}</code><button className="approve" disabled={approving}
                      onClick={() => void approve(selected)}>{approving ? '正在处理…' : '模拟批准'}</button></>}
                  </div>
                  <button className={zellijWebUrl ? 'open-terminal secondary' : 'open-terminal'}
                    onClick={() => void openTerminal(selected)}
                    disabled={focusing || (!demo && (!selected.pane || selected.status === 'exited'))}>
                    <SquareTerminal size={17} />{demo ? '打开终端' : '切回 Zellij'}<ArrowUpRight size={16} />
                  </button>
                  {!demo && !selected.pane && <p className="focus-message">此会话在 Zellij 外启动。</p>}
                  {focusMessage && <p className="focus-message" role="status">{focusMessage}</p>}
                </>
              ) : <p className="empty">选中会话后查看详情</p>}
            </section>
          </div>
        </div>
      </main>
      {terminalOpen && selected && (
        <dialog ref={dialog} onClose={() => setTerminalOpen(false)}>
          <div className="dialog-heading"><h2><SquareTerminal size={19} />模拟终端</h2>
            <button aria-label="关闭终端" onClick={() => dialog.current?.close()}><X size={20} /></button>
          </div>
          <p>{selected.title}</p>
          <div className="terminal-location">{selected.zellij_session} / {selected.pane}</div>
          <pre>{selected.output}</pre>
        </dialog>
      )}
    </div>
  )
}

/** 工具标识与状态分别渲染，让同一行的两类信息便于扫读。 */
function ToolIcon({ tool }: { tool: string }) {
  const icons: Record<string, ReactNode> = {
    'Claude Code': <Activity size={19} />, Codex: <Command size={18} />, OpenCode: <Code2 size={19} />,
    Pi: <Orbit size={19} />,
    'TRAE CLI': <SquareTerminal size={19} />,
  }
  return <span className={`tool-icon ${tool.toLowerCase().replace(' ', '-')}`}>{icons[tool]}</span>
}

/** 状态同时保留文本和颜色。 */
function Badge({ status }: { status: Status }) {
  return <span className={`badge ${status}`}><i />{statuses[status].label}</span>
}

/** 用本地时间展示 Rust 返回的事件时间戳。 */
function formatTime(timestamp: number) {
  return new Date(timestamp * 1000).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit', second: '2-digit' })
}

createRoot(document.getElementById('root')!).render(<App />)
