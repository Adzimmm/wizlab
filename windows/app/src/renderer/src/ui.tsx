// Shared interface pieces in the WizLab "Studio" style (StudioStyle.swift): headings, cards, drop areas, buttons and controls.
import { useEffect, useRef, useState, type CSSProperties, type DragEvent, type ReactNode } from 'react'
import { iconColors } from '@shared/theme'
import { Icon } from './icons'
import { blobUrl, wiz } from './api'
import { dialogs, useStore } from './store'

export function ToolIcon({ symbol, size = 54 }: { symbol: string; size?: number }) {
  const [a, b] = iconColors(symbol)
  return (
    <div className="tool-icon" style={{ width: size, height: size, background: `linear-gradient(135deg, ${a}, ${b})`, boxShadow: `0 3px 6px ${b}29` }} aria-hidden="true">
      <Icon name={symbol} size={Math.round(size * 0.43)} strokeWidth={1.9} />
    </div>
  )
}

export function Heading({ title, subtitle, icon }: { title: string; subtitle: string; icon: string }) {
  return (
    <div className="heading">
      <div>
        <h1>{title}</h1>
        <p>{subtitle}</p>
      </div>
      <ToolIcon symbol={icon} />
    </div>
  )
}

export function Card({ children, className = '', style, ...rest }: { children: ReactNode; className?: string; style?: CSSProperties } & React.HTMLAttributes<HTMLDivElement>) {
  return <div className={`card ${className}`} style={style} {...rest}>{children}</div>
}

/** Files dropped from Explorer, as absolute paths. */
export function droppedPaths(event: DragEvent): string[] {
  return Array.from(event.dataTransfer.files).map((f) => wiz.files.pathOf(f)).filter(Boolean)
}

export function useFileDrop(onAdd: (paths: string[]) => void, disabled = false) {
  const [targeted, setTargeted] = useState(false)
  const depth = useRef(0)
  const props = {
    onDragEnter: (e: DragEvent) => { if (disabled || !e.dataTransfer.types.includes('Files')) return; e.preventDefault(); depth.current++; setTargeted(true) },
    onDragOver: (e: DragEvent) => { if (disabled || !e.dataTransfer.types.includes('Files')) return; e.preventDefault(); e.dataTransfer.dropEffect = 'copy' },
    onDragLeave: () => { depth.current = Math.max(0, depth.current - 1); if (depth.current === 0) setTargeted(false) },
    onDrop: (e: DragEvent) => {
      depth.current = 0; setTargeted(false)
      if (disabled || !e.dataTransfer.types.includes('Files')) return
      e.preventDefault(); e.stopPropagation()
      const paths = droppedPaths(e)
      if (paths.length) onAdd(paths)
    }
  }
  return { targeted, props }
}

export function DropArea({ title, detail, symbol, button = 'Choose files', onChoose, onAdd, disabled = false }: {
  title: string; detail: string; symbol: string; button?: string; onChoose: () => void; onAdd: (paths: string[]) => void; disabled?: boolean
}) {
  const { targeted, props } = useFileDrop(onAdd, disabled)
  return (
    <button type="button" className={`drop-area${targeted ? ' targeted' : ''}`} onClick={onChoose} disabled={disabled} aria-label={`${button}. ${title}. ${detail}`} {...props}>
      <span className="drop-symbol"><Icon name={symbol} size={26} strokeWidth={1.4} /></span>
      <span className="drop-text">
        <strong>{targeted ? 'Drop to add your files' : title}</strong>
        <span>{detail}</span>
      </span>
      <span className="drop-button">{button}</span>
    </button>
  )
}

export function StatusBadge({ text, busy = false, done = false }: { text: string; busy?: boolean; done?: boolean }) {
  return (
    <span className={`status-badge${busy ? ' busy' : done ? ' done' : ''}`}>
      <Icon name={busy ? 'arrow.triangle.2.circlepath' : done ? 'checkmark.circle.fill' : 'circle.fill'} size={11} />
      {text}
    </span>
  )
}

export function WorkflowSteps({ current, labels = ['Add files', 'Choose a tool', 'Save your result'] }: { current: number; labels?: string[] }) {
  return (
    <div className="workflow">
      {labels.map((label, index) => (
        <div className="workflow-step" key={label}>
          {index > 0 && <span className="workflow-line" aria-hidden="true" />}
          <span className={`workflow-dot${index <= current ? ' on' : ''}`}>{index < current ? <Icon name="checkmark" size={11} strokeWidth={3} /> : index + 1}</span>
          <span className={index === current ? 'workflow-label current' : 'workflow-label'}>{label}</span>
        </div>
      ))}
    </div>
  )
}

export function Segmented<T extends string | number | boolean>({ value, options, onChange, label, disabled }: {
  value: T; options: { value: T; label: string; disabled?: boolean }[]; onChange: (value: T) => void; label: string; disabled?: boolean
}) {
  return (
    <div className="segmented" role="radiogroup" aria-label={label}>
      {options.map((o) => (
        <button key={String(o.value)} type="button" role="radio" aria-checked={o.value === value} className={o.value === value ? 'on' : ''}
          disabled={disabled || o.disabled} onClick={() => onChange(o.value)}>{o.label}</button>
      ))}
    </div>
  )
}

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (value: boolean) => void; label: string; disabled?: boolean }) {
  return (
    <label className={`toggle${disabled ? ' disabled' : ''}`}>
      <span>{label}</span>
      <input type="checkbox" role="switch" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span className="switch" aria-hidden="true" />
    </label>
  )
}

export function Range({ value, min, max, step, onChange, label, disabled }: { value: number; min: number; max: number; step: number; onChange: (value: number) => void; label: string; disabled?: boolean }) {
  const fill = ((value - min) / Math.max(1e-9, max - min)) * 100
  return <input className="range" type="range" min={min} max={max} step={step} value={value} disabled={disabled} aria-label={label}
    style={{ '--fill': `${fill}%` } as CSSProperties} onChange={(e) => onChange(Number(e.target.value))} />
}

export function Select<T extends string | number>({ value, options, onChange, label, disabled, hideLabel }: {
  value: T; options: { value: T; label: string }[]; onChange: (value: T) => void; label: string; disabled?: boolean; hideLabel?: boolean
}) {
  return (
    <label className={`select-row${hideLabel ? ' bare' : ''}`}>
      {!hideLabel && <span>{label}</span>}
      <select value={String(value)} disabled={disabled} aria-label={label}
        onChange={(e) => { const o = options.find((x) => String(x.value) === e.target.value); if (o) onChange(o.value) }}>
        {options.map((o) => <option key={String(o.value)} value={String(o.value)}>{o.label}</option>)}
      </select>
    </label>
  )
}

export function ProgressBar({ value }: { value: number }) {
  return <div className="progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(value * 100)}><span style={{ width: `${Math.max(0, Math.min(1, value)) * 100}%` }} /></div>
}

export const Spinner = ({ small = false }: { small?: boolean }) => <span className={`spinner${small ? ' small' : ''}`} role="status" aria-label="Working" />

export function Disclosure({ title, children, open }: { title: string; children: ReactNode; open?: boolean }) {
  return <details className="disclosure" open={open}><summary>{title}</summary><div>{children}</div></details>
}

export function BottomBar({ children }: { children: ReactNode }) {
  return <div className="bottom-bar">{children}</div>
}

export function LockNote({ text }: { text: string }) {
  return <p className="lock-note"><Icon name="lock.shield" size={13} />{text}</p>
}

export function useObjectUrl(data: Uint8Array | null | undefined, mime: string): string | null {
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    if (!data) { setUrl(null); return }
    const made = blobUrl(data, mime)
    setUrl(made)
    return () => URL.revokeObjectURL(made)
  }, [data, mime])
  return url
}

/** A preview of any image file the app can read (HEIC, RAW, TIFF… are decoded by the main process). */
export function useImagePreview(path: string | null | undefined, edge = 1400): { url: string | null; failed: boolean } {
  const [state, setState] = useState<{ data: Uint8Array | null; failed: boolean }>({ data: null, failed: false })
  useEffect(() => {
    let live = true
    setState({ data: null, failed: false })
    if (path) wiz.images.preview(path, edge).then((r) => { if (live) setState({ data: r.data, failed: false }) }, () => { if (live) setState({ data: null, failed: true }) })
    return () => { live = false }
  }, [path, edge])
  const url = useObjectUrl(state.data, 'image/png')
  return { url, failed: state.failed }
}

export function BeforeAfter({ before, after }: { before: string | null; after: string | null }) {
  const pane = (url: string | null, title: string) => (
    <div className="before-after-pane">
      <span>{title}</span>
      <div className="before-after-image">{url ? <img src={url} alt={`${title} preview`} /> : <em>Preview unavailable</em>}</div>
    </div>
  )
  return <div className="before-after">{pane(before, 'Before')}{pane(after, 'After')}</div>
}

/** Fast hover hints for any element with data-tip (like fastHelp on the Mac); data-tip-side="right" places them beside. */
export function TooltipLayer() {
  const [tip, setTip] = useState<{ text: string; x: number; y: number; right: boolean } | null>(null)
  const timer = useRef<number>(0)
  useEffect(() => {
    const over = (e: PointerEvent) => {
      const target = (e.target as Element | null)?.closest?.('[data-tip]') as HTMLElement | null
      window.clearTimeout(timer.current)
      if (!target || !target.dataset.tip) { setTip(null); return }
      timer.current = window.setTimeout(() => {
        const r = target.getBoundingClientRect()
        const right = target.dataset.tipSide === 'right'
        setTip({ text: target.dataset.tip!, x: right ? r.right + 10 : r.left + r.width / 2, y: right ? r.top + r.height / 2 : r.bottom + 8, right })
      }, 120)
    }
    const hide = () => { window.clearTimeout(timer.current); setTip(null) }
    document.addEventListener('pointerover', over)
    document.addEventListener('pointerdown', hide)
    window.addEventListener('blur', hide)
    return () => { document.removeEventListener('pointerover', over); document.removeEventListener('pointerdown', hide); window.removeEventListener('blur', hide) }
  }, [])
  const ref = useRef<HTMLDivElement>(null)
  const [shift, setShift] = useState({ x: 0, y: 0 })
  useEffect(() => {
    if (!tip || !ref.current) return
    const r = ref.current.getBoundingClientRect()
    const x = r.right > window.innerWidth - 8 ? window.innerWidth - 8 - r.right : r.left < 8 ? 8 - r.left : 0
    const y = r.bottom > window.innerHeight - 8 ? -(r.height + 16 + (tip.right ? 0 : 24)) : 0
    setShift({ x, y })
  }, [tip])
  if (!tip) return null
  return (
    <div ref={ref} className={`tooltip${tip.right ? ' right' : ''}`} style={{ left: tip.x + shift.x, top: tip.y + shift.y }} role="tooltip">{tip.text}</div>
  )
}

export function DialogHost() {
  const { current } = useStore(dialogs)
  const first = useRef<HTMLButtonElement>(null)
  useEffect(() => { first.current?.focus() }, [current])
  useEffect(() => {
    if (!current) return
    const key = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        const cancel = current.buttons.findIndex((b) => b.role === 'cancel')
        close(cancel >= 0 ? cancel : current.buttons.length - 1)
      }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })
  if (!current) return null
  const close = (index: number) => { dialogs.set({ current: null }); current.resolve(index) }
  return (
    <div className="dialog-backdrop" role="presentation">
      <div className="dialog" role="alertdialog" aria-modal="true" aria-labelledby="dialog-title">
        <h2 id="dialog-title">{current.title}</h2>
        {current.message && <p>{current.message}</p>}
        <div className="dialog-buttons">
          {current.buttons.map((b, i) => (
            <button key={b.label} ref={b.role === 'primary' || (i === 0 && !current.buttons.some((x) => x.role === 'primary')) ? first : undefined}
              className={b.role === 'destructive' ? 'btn destructive' : b.role === 'primary' ? 'btn primary-fill' : 'btn'} onClick={() => close(i)}>{b.label}</button>
          ))}
        </div>
      </div>
    </div>
  )
}
