import { useEffect, useRef, useState } from 'react'
import type { KeyboardEvent, PointerEvent } from 'react'

const sizes = {
  width: {
    min: 270, initial: 335, property: '--sessions-width', storage: 'agent-deck-session-width',
    name: '调整会话列表宽度', controls: 'session-list', orientation: 'vertical',
    decrease: 'ArrowLeft', increase: 'ArrowRight',
  },
  height: {
    min: 360, initial: 560, property: '--terminal-height', storage: 'agent-deck-terminal-height',
    name: '调整终端高度', controls: 'embedded-zellij-terminal', orientation: 'horizontal',
    decrease: 'ArrowUp', increase: 'ArrowDown',
  },
} as const

type Dimension = keyof typeof sizes

/** 读取分隔线另一侧的空间，宽度保留终端的 380px，长终端允许页面滚动。 */
function maximum(separator: HTMLDivElement, dimension: Dimension) {
  return dimension === 'width'
    ? Math.max(sizes.width.min, separator.parentElement!.clientWidth - separator.offsetWidth - 380)
    : Math.max(1200, window.innerHeight)
}

/** 两个方向共用指针捕获、键盘操作、最小限制和存储。 */
export function ResizeHandle({ dimension }: { dimension: Dimension }) {
  const config = sizes[dimension]
  const handle = useRef<HTMLDivElement>(null)
  const drag = useRef<{ pointer: number; start: number; initial: number; lastY: number } | null>(null)
  const scrollFrame = useRef<number | null>(null)
  const [bounds, setBounds] = useState<{ current: number; max: number }>({
    current: config.initial, max: config.initial,
  })

  useEffect(() => {
    const separator = handle.current!
    const workspace = separator.parentElement!
    const target = separator.previousElementSibling!
    const saved = Number(localStorage.getItem(config.storage))
    if (saved >= config.min) {
      const restored = dimension === 'height' ? Math.min(saved, maximum(separator, dimension)) : saved
      workspace.style.setProperty(config.property, `${restored}px`)
    }

    // 同步渲染后尺寸，保证键盘和辅助技术使用实际列宽或高度。
    const sync = () => setBounds({
      current: Math.round(target.getBoundingClientRect()[dimension]),
      max: maximum(separator, dimension),
    })
    const observer = new ResizeObserver(sync)
    observer.observe(workspace)
    observer.observe(target)
    window.addEventListener('resize', sync)
    return () => {
      observer.disconnect()
      window.removeEventListener('resize', sync)
      workspace.classList.remove('resizing-split')
      if (scrollFrame.current !== null) cancelAnimationFrame(scrollFrame.current)
    }
  }, [config, dimension])

  /** 按当前视口限制拖动和键盘调整结果。 */
  function size(separator: HTMLDivElement, desired: number) {
    const next = Math.max(config.min, Math.min(Math.round(desired), maximum(separator, dimension)))
    separator.parentElement!.style.setProperty(config.property, `${next}px`)
    return next
  }

  /** 记录指针与分隔线的初始偏移，按下时尺寸不跳动。 */
  function start(event: PointerEvent<HTMLDivElement>) {
    if (!event.isPrimary || event.button !== 0) return
    const separator = event.currentTarget
    drag.current = {
      pointer: event.pointerId,
      start: dimension === 'width' ? event.pageX : event.pageY,
      initial: separator.previousElementSibling!.getBoundingClientRect()[dimension],
      lastY: event.clientY,
    }
    separator.setPointerCapture(event.pointerId)
    separator.parentElement!.classList.add('resizing-split')
    separator.focus({ preventScroll: true })
  }

  /** 底边接近视口下沿时跟随滚动，用户可以一次拖出高于视口的终端。 */
  function scrollDown(separator: HTMLDivElement) {
    scrollFrame.current = null
    const active = drag.current
    if (!active || active.lastY < window.innerHeight - 32) return
    window.scrollBy(0, 12)
    const next = size(separator, active.initial + active.lastY + window.scrollY - active.start)
    if (next < maximum(separator, dimension)) {
      scrollFrame.current = requestAnimationFrame(() => scrollDown(separator))
    }
  }

  /** 捕获指针后，即使指针划过终端 iframe 也能持续调整。 */
  function move(event: PointerEvent<HTMLDivElement>) {
    const active = drag.current
    if (active?.pointer !== event.pointerId) return
    const separator = event.currentTarget
    const position = dimension === 'width' ? event.pageX : event.pageY
    size(separator, active.initial + position - active.start)
    active.lastY = event.clientY
    if (dimension === 'height' && active.lastY >= window.innerHeight - 32 && scrollFrame.current === null) {
      scrollFrame.current = requestAnimationFrame(() => scrollDown(separator))
    }
  }

  /** 一次拖动结束后才写入存储，两个方向分别记忆。 */
  function end(event: PointerEvent<HTMLDivElement>) {
    if (drag.current?.pointer !== event.pointerId) return
    const separator = event.currentTarget
    drag.current = null
    if (scrollFrame.current !== null) {
      cancelAnimationFrame(scrollFrame.current)
      scrollFrame.current = null
    }
    separator.parentElement!.classList.remove('resizing-split')
    const current = separator.previousElementSibling!.getBoundingClientRect()[dimension]
    localStorage.setItem(config.storage, String(Math.round(current)))
  }

  /** 方向键逐步调整，Shift 加速，Home 和 End 直接跳到边界。 */
  function adjust(event: KeyboardEvent<HTMLDivElement>) {
    const step = event.shiftKey ? 48 : 16
    const targets: Record<string, number> = {
      [config.decrease]: bounds.current - step,
      [config.increase]: bounds.current + step,
      Home: config.min,
      End: bounds.max,
    }
    const target = targets[event.key]
    if (typeof target !== 'number') return
    event.preventDefault()
    localStorage.setItem(config.storage, String(size(event.currentTarget, target)))
  }

  return (
    <div ref={handle} className={dimension === 'width' ? 'session-split' : 'terminal-split'}
      role="separator" tabIndex={0} aria-label={config.name} aria-orientation={config.orientation}
      aria-controls={config.controls} aria-valuemin={config.min}
      aria-valuemax={bounds.max} aria-valuenow={bounds.current} onPointerDown={start}
      onPointerMove={move} onLostPointerCapture={end} onKeyDown={adjust} />
  )
}
