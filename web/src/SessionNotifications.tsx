import { useEffect, useRef, useState } from 'react'
import { Bell, BellRing } from 'lucide-react'

export type SessionNotice = {
  sequence: number
  status: 'attention' | 'finished'
  title: string
  detail: string
  created_at: number
}

type Source = { id: number | string; tool: string; notifications?: SessionNotice[] }
const desktopKey = 'agent-deck-desktop-notifications'
const readKey = 'agent-deck-read-notifications'
const labels = { attention: '待处理', finished: '本轮结束' }

/** 汇总真实会话的近期事件，处理本地已读和可选的桌面提醒。 */
export function SessionNotifications({ sessions, onSelect }: {
  sessions: Source[]
  onSelect: (id: Source['id']) => void
}) {
  const entries = sessions.flatMap(session => (session.notifications ?? []).map(event => ({
    ...event, key: `${session.id}:${event.sequence}`, sessionId: session.id, tool: session.tool,
  }))).sort((a, b) => b.created_at - a.created_at || b.sequence - a.sequence).slice(0, 30)
  const [open, setOpen] = useState(false)
  const [read, setRead] = useState(() => localStorage.getItem(readKey)?.split('|') ?? [])
  const [desktop, setDesktop] = useState(() => localStorage.getItem(desktopKey) === 'on')
  const [message, setMessage] = useState('')
  const known = useRef(entries.map(entry => entry.key))
  const unread = entries.filter(entry => !read.includes(entry.key)).length
  const supported = 'Notification' in window

  // 首次加载只展示历史。后续轮询遇到新事件时，才发送桌面提醒。
  useEffect(() => {
    const fresh = entries.filter(entry => !known.current.includes(entry.key))
    known.current = entries.map(entry => entry.key)
    if (!desktop || !supported || Notification.permission !== 'granted') return

    for (const entry of fresh) {
      try {
        const notice = new Notification(`${labels[entry.status]} · ${entry.title}`, {
          body: `${entry.tool} · ${entry.detail}`,
          tag: entry.key,
        })
        notice.onclick = () => {
          window.focus()
          onSelect(entry.sessionId)
          notice.close()
        }
      } catch {
        setMessage('当前浏览器无法显示桌面通知，仍可在这里查看。')
        break
      }
    }
  }, [desktop, entries, onSelect, supported])

  /** 打开面板即读，保留按会话跳转的入口。 */
  function toggle() {
    if (!open) {
      const seen = entries.map(entry => entry.key)
      setRead(seen)
      localStorage.setItem(readKey, seen.join('|'))
    }
    setOpen(!open)
  }

  /** 仅由按钮触发浏览器授权，可随时关闭桌面提醒。 */
  async function toggleDesktop() {
    setMessage('')
    if (desktop) {
      setDesktop(false)
      localStorage.removeItem(desktopKey)
      return
    }
    const permission = await Notification.requestPermission()
    if (permission !== 'granted') {
      setMessage('浏览器未授权桌面通知。')
      return
    }
    localStorage.setItem(desktopKey, 'on')
    setDesktop(true)
  }

  return (
    <div className="session-notifications">
      <button className="environment-switch notification-toggle" onClick={toggle} aria-expanded={open}
        aria-controls="session-notification-list">
        <Bell size={15} />通知{unread > 0 && <span className="notification-count">{unread}</span>}
      </button>
      {open && (
        <section className="notification-panel" id="session-notification-list" aria-label="会话通知">
          <div className="notification-heading">
            <h2>会话通知</h2>
            {supported && <button className="environment-switch" onClick={() => void toggleDesktop()}>
              <BellRing size={14} />{desktop ? '关闭桌面通知' : '开启桌面通知'}
            </button>}
          </div>
          {message && <p className="notification-empty" role="status">{message}</p>}
          {entries.length === 0
            ? <p className="notification-empty">还没有待处理或本轮结束的事件</p>
            : <ul>{entries.map(entry => (
              <li key={entry.key}>
                <button onClick={() => { onSelect(entry.sessionId); setOpen(false) }}>
                  <strong>{entry.title}</strong>
                  <small>{labels[entry.status]} · {entry.tool}</small>
                  <span>{entry.detail}</span>
                </button>
              </li>
            ))}</ul>}
        </section>
      )}
    </div>
  )
}
