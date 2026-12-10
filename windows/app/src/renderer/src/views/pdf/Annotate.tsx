// Annotate (Edit → Annotate): select, highlight / underline / strikethrough, comment, rectangle, ellipse, arrow and draw.
// Highlights follow the text (QuadPoints) and stay on it; shapes, drawings and comments can be moved.
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react'
import { PDFDocument } from 'pdf-lib'
import * as pdfjs from 'pdfjs-dist'
import type { PageViewport, PDFPageProxy } from 'pdfjs-dist'
import { app, createStore, updateSettings, useStore } from '../../store'
import { Icon } from '../../icons'
import { Range, Segmented } from '../../ui'
import { addMark, deleteMark, isTextMark, markKind, readMarks, updateMark, type Mark, type MarkType, type RGB } from './annots'
import { ColorGridPicker, css, hex, parseSaved, Swatch, type RGBA } from './ColorPicker'
import { edit, pdf, undoRedo } from './model'
import { applyLine, cancelLine, startLine } from './editText'
import { wiz } from '../../api'
import { addPicture, addTextBox } from './insertEngine'
import { insertState } from './insertState'
import { pdfFor } from './render'

export type AnnotTool = 'select' | 'highlight' | 'note' | 'rectangle' | 'ellipse' | 'arrow' | 'pen' | 'text' | 'image' | 'redact' | 'edittext'
interface AnnotateState { tool: AnnotTool; markStyle: 0 | 1 | 2; selected: string | null; highlightColor: RGBA; color: RGBA; lineWidth: number; styled: string | null }
export const annotate = createStore<AnnotateState>({
  tool: 'select', markStyle: 0, selected: null, highlightColor: { r: 1, g: 0.85, b: 0.2, a: 1 }, color: { r: 0.85, g: 0.15, b: 0.15, a: 1 }, lineWidth: 2, styled: null
})

/** Windows shortcuts: Ctrl+Alt+letter (Ctrl+Shift+S is Save, so the Mac's ⌃⌘ letters move to Ctrl+Alt). */
export const shortcuts: { tool: AnnotTool; style?: 0 | 1 | 2; key: string; title: string; icon: string }[] = [
  { tool: 'select', key: 'V', title: 'Select', icon: 'cursorarrow' },
  { tool: 'highlight', style: 0, key: 'H', title: 'Highlight', icon: 'highlighter' },
  { tool: 'highlight', style: 1, key: 'U', title: 'Underline mark', icon: 'underline' },
  { tool: 'highlight', style: 2, key: 'S', title: 'Strikethrough mark', icon: 'strikethrough' },
  { tool: 'note', key: 'N', title: 'Comment', icon: 'text.bubble' },
  { tool: 'rectangle', key: 'R', title: 'Rectangle', icon: 'rectangle' },
  { tool: 'ellipse', key: 'O', title: 'Ellipse', icon: 'circle' },
  { tool: 'arrow', key: 'A', title: 'Arrow', icon: 'arrow.up.right' },
  { tool: 'pen', key: 'P', title: 'Draw', icon: 'pencil.tip' }
]
export const shortcutLabel = (tool: AnnotTool, style?: number) => {
  const s = shortcuts.find((e) => e.tool === tool && (style === undefined || e.style === undefined || e.style === style))
  return s ? `Ctrl+Alt+${s.key}` : ''
}
const swatches: RGBA[] = [[0, 0, 0], [0.05, 0.2, 0.45], [0.85, 0.15, 0.15], [0.1, 0.5, 0.25], [0.95, 0.6, 0.1], [0.5, 0.5, 0.5]].map(([r, g, b]) => ({ r, g, b, a: 1 }))
const highlightSwatches: RGBA[] = [[1, 0.85, 0.2], [0.55, 0.9, 0.45], [0.5, 0.8, 1], [1, 0.6, 0.8], [1, 0.7, 0.35], [0.8, 0.65, 1]].map(([r, g, b]) => ({ r, g, b, a: 1 }))
const rgb = (c: RGBA): RGB => [c.r, c.g, c.b]
const styleType: MarkType[] = ['Highlight', 'Underline', 'StrikeOut']
const textTools: AnnotTool[] = ['highlight', 'redact']

/** Edit Text: the picked line is typed over in place, previewed in its Text Styles; Enter writes it into the PDF. */
function LineEditor() {
  const ins = useStore(insertState)
  const L = ins.line!, st = ins.lineStyle
  const family = st.family === 'Original' ? 'Arial, sans-serif' : st.family === 'Times' ? '"Times New Roman", serif' : st.family === 'Courier' ? '"Courier New", monospace' : 'Arial, sans-serif'
  return (
    <input className="line-editor" autoFocus value={ins.lineText} aria-label="Edit line"
      style={{ left: L.x - 3, top: L.y - 3, minWidth: L.w + 24, height: Math.max(L.h, st.size * L.scale * 1.15) + 6, fontSize: st.size * L.scale * 0.92, fontFamily: family,
        fontWeight: st.bold ? 700 : 400, fontStyle: st.italic ? 'italic' : 'normal', textDecoration: [st.underline && 'underline', st.strike && 'line-through'].filter(Boolean).join(' ') || 'none',
        color: `rgb(${st.color.map((c) => Math.round(c * 255)).join(',')})` }}
      onChange={(ev) => insertState.set({ lineText: ev.target.value })}
      onKeyDown={(ev) => { if (ev.key === 'Enter') { ev.preventDefault(); applyLine() } else if (ev.key === 'Escape') cancelLine() }} />
  )
}

/** The text box being typed: Enter adds it as real PDF text, Shift+Enter starts a new line, Esc cancels. */
function TextEditor({ scale }: { scale: number }) {
  const ins = useStore(insertState)
  const [text, setText] = useState('')
  const done = useRef(false)
  const e = ins.editing!
  const opened = useRef(Date.now())
  const commit = () => {
    if (done.current) return
    done.current = true
    insertState.set({ editing: null })
    if (text.trim()) void serial(() => edit((doc) => addTextBox(doc, e.page, e.pdfX, e.pdfY, text, insertState.get().style), 'Text added.'))
  }
  const s = ins.style
  return (
    <textarea className="text-editor" autoFocus value={text} aria-label="New text"
      style={{ left: e.x, top: e.y, fontSize: s.size * scale, fontFamily: s.family === 'Times' ? 'Times New Roman, serif' : s.family === 'Courier' ? 'Courier New, monospace' : 'Arial, sans-serif',
        fontWeight: s.bold ? 700 : 400, fontStyle: s.italic ? 'italic' : 'normal', color: `rgb(${s.color.map((c) => Math.round(c * 255)).join(',')})`, textAlign: (['left', 'center', 'right'] as const)[s.align] }}
      onChange={(ev) => setText(ev.target.value)} onBlur={(ev) => { if (Date.now() - opened.current < 300) ev.currentTarget.focus(); else commit() }}
      onKeyDown={(ev) => { if (ev.key === 'Enter' && !ev.shiftKey) { ev.preventDefault(); commit() } else if (ev.key === 'Escape') { done.current = true; insertState.set({ editing: null }) } }} />
  )
}

// Marks of the current document version, read once per version.
const markCache = new Map<number, Promise<Mark[]>>()
export function useMarks(): Mark[] {
  const { revision, bytes } = useStore(pdf)
  const [marks, setMarks] = useState<Mark[]>([])
  useEffect(() => {
    let live = true
    if (!bytes) { setMarks([]); return }
    let job = markCache.get(revision)
    if (!job) {
      job = PDFDocument.load(bytes, { updateMetadata: false }).then(readMarks).catch(() => [])
      markCache.set(revision, job)
      for (const key of markCache.keys()) if (key < revision - 3) markCache.delete(key)
    }
    void job.then((m) => { if (live) setMarks(m) })
    return () => { live = false }
  }, [revision, bytes])
  return marks
}
const selectedMark = (marks: Mark[]) => marks.find((m) => m.id === annotate.get().selected) ?? null

/** Changes one mark; repeated styling of the same mark stays one undo step (like the Mac app). */
async function changeMark(mark: Mark, patch: Parameters<typeof updateMark>[2], status: string): Promise<void> {
  const first = annotate.get().styled !== mark.id
  annotate.set({ styled: mark.id })
  await edit((doc) => updateMark(doc, mark, patch), status, first)
}
export async function deleteSelected(marks: Mark[]): Promise<void> {
  const mark = selectedMark(marks)
  if (!mark) return
  annotate.set({ selected: null, styled: null })
  await edit((doc) => deleteMark(doc, mark), `${markKind(mark.type)} deleted.`)
}

// Marks made at once (a selection across pages) are added one after another, never dropped.
let chain: Promise<unknown> = Promise.resolve()
function serial(task: () => Promise<void>): Promise<void> {
  const next = chain.then(task, task)
  chain = next.catch(() => undefined)
  return next
}

/** Lines of selected text on one page, as QuadPoints in PDF space. */
function selectionQuads(layer: HTMLElement, viewport: PageViewport): number[] {
  const selection = window.getSelection()
  if (!selection || selection.isCollapsed) return []
  const box = layer.getBoundingClientRect()
  const rects: DOMRect[] = []
  for (let i = 0; i < selection.rangeCount; i++) {
    for (const r of Array.from(selection.getRangeAt(i).getClientRects())) {
      if (r.width < 1 || r.height < 1) continue
      const cx = r.left + r.width / 2, cy = r.top + r.height / 2
      if (cx >= box.left && cx <= box.right && cy >= box.top && cy <= box.bottom) rects.push(r)
    }
  }
  rects.sort((a, b) => a.top - b.top || a.left - b.left)
  const lines: { left: number; top: number; right: number; bottom: number }[] = []
  for (const r of rects) {
    const line = lines.find((l) => Math.min(l.bottom, r.bottom) - Math.max(l.top, r.top) > Math.min(r.height, l.bottom - l.top) * 0.5 && r.left - l.right < r.height * 0.8)
    if (line) { line.left = Math.min(line.left, r.left); line.right = Math.max(line.right, r.right); line.top = Math.min(line.top, r.top); line.bottom = Math.max(line.bottom, r.bottom) }
    else lines.push({ left: r.left, top: r.top, right: r.right, bottom: r.bottom })
  }
  const pt = (x: number, y: number) => viewport.convertToPdfPoint(x - box.left, y - box.top)
  return lines.flatMap((l) => [...pt(l.left, l.top), ...pt(l.right, l.top), ...pt(l.left, l.bottom), ...pt(l.right, l.bottom)])
}

export function PageOverlay({ index, width, data, versionKey }: { index: number; width: number; data: Uint8Array; versionKey: string }) {
  const a = useStore(annotate)
  const ins = useStore(insertState)
  const marks = useMarks().filter((m) => m.page === index)
  const [view, setView] = useState<{ page: PDFPageProxy; viewport: PageViewport } | null>(null)
  const [hasText, setHasText] = useState(true)
  const textLayer = useRef<HTMLDivElement>(null)
  const [draft, setDraft] = useState<{ kind: AnnotTool; points: number[][]; dx?: number; dy?: number; id?: string } | null>(null)
  useEffect(() => {
    let live = true
    void pdfFor(versionKey, data).then((doc) => doc.getPage(index + 1)).then((page) => {
      if (!live) return
      const viewport = page.getViewport({ scale: width / page.getViewport({ scale: 1 }).width })
      setView({ page, viewport })
    }).catch(() => undefined)
    return () => { live = false }
  }, [versionKey, data, index, width])
  // The text layer makes text selectable for Highlight / Underline / Strikethrough.
  useEffect(() => {
    const el = textLayer.current
    if (!el || !view || !textTools.includes(a.tool)) return
    let cancelled = false
    el.replaceChildren()
    el.style.setProperty('--total-scale-factor', String(view.viewport.scale))
    void view.page.getTextContent().then((content) => {
      if (cancelled) return
      setHasText(content.items.some((i) => 'str' in i && i.str.trim().length > 0))
      return new pdfjs.TextLayer({ textContentSource: content, container: el, viewport: view.viewport }).render()
    }).catch(() => undefined)
    return () => { cancelled = true }
  }, [view, a.tool])
  useEffect(() => {
    if (!textTools.includes(a.tool) || !view) return
    const up = () => {
      const el = textLayer.current
      if (!el) return
      const quads = selectionQuads(el, view.viewport)
      if (!quads.length) return
      window.getSelection()?.removeAllRanges()
      if (annotate.get().tool === 'redact') { insertState.set((i) => ({ redactions: [...i.redactions, { page: index, quads }] })); return }
      const s = annotate.get()
      void serial(() => edit((doc) => addMark(doc, index, { type: styleType[s.markStyle], color: rgb(s.highlightColor), opacity: s.highlightColor.a, width: 1, contents: '', quads }), `${['Highlight', 'Underline', 'Strikethrough'][s.markStyle]} added.`))
    }
    document.addEventListener('pointerup', up)
    return () => document.removeEventListener('pointerup', up)
  }, [a.tool, view, index])

  if (!view) return null
  const { viewport } = view
  const toPdf = (x: number, y: number) => viewport.convertToPdfPoint(x, y) as [number, number]
  const box = (r: number[]) => { const [x1, y1] = viewport.convertToViewportPoint(r[0], r[1]), [x2, y2] = viewport.convertToViewportPoint(r[2], r[3]); return { x: Math.min(x1, x2), y: Math.min(y1, y2), w: Math.abs(x2 - x1), h: Math.abs(y2 - y1) } }
  const local = (e: ReactPointerEvent) => { const r = (e.currentTarget as SVGElement).getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top] }
  const areaHighlight = a.tool === 'highlight' && !hasText
  const drawing = ['rectangle', 'ellipse', 'arrow', 'pen'].includes(a.tool) || areaHighlight

  const down = (e: ReactPointerEvent<SVGSVGElement>) => {
    if (e.button !== 0) return
    const [x, y] = local(e)
    if (a.tool === 'select') {
      const hit = [...marks].reverse().find((m) => { const b = box(m.rect); return x >= b.x - 4 && x <= b.x + b.w + 4 && y >= b.y - 4 && y <= b.y + b.h + 4 })
      annotate.set({ selected: hit?.id ?? null, styled: hit?.id === annotate.get().selected ? annotate.get().styled : null })
      if (hit && !isTextMark(hit.type)) { e.currentTarget.setPointerCapture(e.pointerId); setDraft({ kind: 'select', points: [[x, y]], dx: 0, dy: 0, id: hit.id }) }
      return
    }
    if (a.tool === 'edittext') {
      e.preventDefault()
      // A click outside the open line applies it, like leaving a text field.
      if (insertState.get().line) { applyLine(); return }
      const [px, py] = toPdf(x, y)
      const bytes = pdf.get().bytes
      if (!bytes || pdf.get().busy) return
      pdf.set({ status: 'Reading the line…' })
      void wiz.pdfium.pick(bytes, index, px, py).then((picked) => {
        if (!picked) { pdf.set({ status: 'Click directly on a line of the PDF’s own text.' }); return }
        const [l, b, r, t] = picked.box
        const p1 = viewport.convertToViewportPoint(l, t), p2 = viewport.convertToViewportPoint(r, b)
        startLine({ page: index, picked, x: Math.min(p1[0], p2[0]), y: Math.min(p1[1], p2[1]), w: Math.abs(p2[0] - p1[0]), h: Math.abs(p2[1] - p1[1]), scale: viewport.scale })
      }).catch(() => pdf.set({ status: 'This line cannot be edited.' }))
      return
    }
    if (a.tool === 'text') {
      e.preventDefault() // keep the new text box focused
      const [pdfX, pdfY] = toPdf(x, y)
      insertState.set({ editing: { page: index, x, y, pdfX, pdfY } })
      return
    }
    if (a.tool === 'image') {
      const image = insertState.get().image
      if (!image) return
      const [cx, cy] = toPdf(x, y)
      void serial(() => edit((doc) => addPicture(doc, index, image, cx, cy), `${image.name} added.`)).then(() => annotate.set({ tool: 'select' }))
      return
    }
    if (a.tool === 'note') {
      const [px, py] = toPdf(x, y)
      const s = annotate.get()
      let id = ''
      void serial(() => edit((doc) => { id = addMark(doc, index, { type: 'Text', rect: [px, py - 24, px + 24, py], color: rgb(s.color), opacity: s.color.a, width: 1, contents: '' }) }, 'Comment added. Type it in the panel.'))
        .then(() => { if (id) annotate.set({ tool: 'select', selected: id, styled: id }) })
      return
    }
    if (drawing) { e.currentTarget.setPointerCapture(e.pointerId); setDraft({ kind: areaHighlight ? 'highlight' : a.tool, points: [[x, y], [x, y]] }) }
  }
  const move = (e: ReactPointerEvent<SVGSVGElement>) => {
    if (!draft) return
    const [x, y] = local(e)
    if (draft.kind === 'select') setDraft({ ...draft, dx: x - draft.points[0][0], dy: y - draft.points[0][1] })
    else if (draft.kind === 'pen') setDraft({ ...draft, points: [...draft.points, [x, y]] })
    else setDraft({ ...draft, points: [draft.points[0], [x, y]] })
  }
  const up = () => {
    if (!draft) return
    const d = draft
    setDraft(null)
    const s = annotate.get()
    if (d.kind === 'select') {
      const mark = marks.find((m) => m.id === d.id)
      if (!mark || (Math.abs(d.dx ?? 0) < 2 && Math.abs(d.dy ?? 0) < 2)) return
      const [x0, y0] = toPdf(0, 0), [x1, y1] = toPdf(d.dx ?? 0, d.dy ?? 0)
      void changeMark(mark, { dx: x1 - x0, dy: y1 - y0 }, `${markKind(mark.type)} moved.`)
      return
    }
    const [[sx, sy], [ex, ey]] = [d.points[0], d.points[d.points.length - 1]]
    if (d.kind !== 'pen' && Math.abs(ex - sx) < 4 && Math.abs(ey - sy) < 4) return
    const color = rgb(s.color), opacity = s.color.a, width = s.lineWidth
    if (d.kind === 'pen') {
      const stroke = d.points.flatMap(([x, y]) => toPdf(x, y))
      void serial(() => edit((doc) => addMark(doc, index, { type: 'Ink', color, opacity, width, contents: '', ink: [stroke] }), 'Drawing added.'))
    } else if (d.kind === 'arrow') {
      void serial(() => edit((doc) => addMark(doc, index, { type: 'Line', color, opacity, width, contents: '', line: [...toPdf(sx, sy), ...toPdf(ex, ey)] }), 'Arrow added.'))
    } else {
      const [ax, ay] = toPdf(sx, sy), [bx, by] = toPdf(ex, ey)
      const rect: Mark['rect'] = [Math.min(ax, bx), Math.min(ay, by), Math.max(ax, bx), Math.max(ay, by)]
      if (d.kind === 'highlight') {
        const quads = [rect[0], rect[3], rect[2], rect[3], rect[0], rect[1], rect[2], rect[1]]
        void serial(() => edit((doc) => addMark(doc, index, { type: styleType[s.markStyle], color: rgb(s.highlightColor), opacity: s.highlightColor.a, width: 1, contents: '', quads }), 'Area marked.'))
      } else void serial(() => edit((doc) => addMark(doc, index, { type: d.kind === 'rectangle' ? 'Square' : 'Circle', rect, color, opacity, width, contents: '' }), `${d.kind === 'rectangle' ? 'Rectangle' : 'Ellipse'} added.`))
    }
  }
  const selected = marks.find((m) => m.id === a.selected)
  const stroke = css(a.color)
  return (
    <div className="annot-layer" style={{ width: viewport.width, height: viewport.height }}>
      <div ref={textLayer} className="textLayer" style={{ display: textTools.includes(a.tool) && hasText ? 'block' : 'none' }} />
      <svg className={`annot-svg tool-${a.tool}${textTools.includes(a.tool) && hasText ? ' passthrough' : ''}`} width={viewport.width} height={viewport.height}
        onPointerDown={down} onPointerMove={move} onPointerUp={up} onPointerCancel={() => setDraft(null)}>
        {ins.redactions.filter((r) => r.page === index).flatMap((r, n) => Array.from({ length: r.quads.length / 8 }, (_, q) => {
          const pts = [0, 2, 4, 6].map((k) => viewport.convertToViewportPoint(r.quads[q * 8 + k], r.quads[q * 8 + k + 1]))
          const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1])
          return <rect key={`${n}-${q}`} className="redact-box" x={Math.min(...xs)} y={Math.min(...ys)} width={Math.max(...xs) - Math.min(...xs)} height={Math.max(...ys) - Math.min(...ys)} />
        }))}
        {selected && (() => {
          const b = box(selected.rect)
          const dx = draft?.kind === 'select' ? draft.dx ?? 0 : 0, dy = draft?.kind === 'select' ? draft.dy ?? 0 : 0
          return <rect className="annot-selection" x={b.x - 3 + dx} y={b.y - 3 + dy} width={b.w + 6} height={b.h + 6} rx={3} />
        })()}
        {draft && draft.kind !== 'select' && (() => {
          const [[sx, sy], [ex, ey]] = [draft.points[0], draft.points[draft.points.length - 1]]
          const x = Math.min(sx, ex), y = Math.min(sy, ey), w = Math.abs(ex - sx), h = Math.abs(ey - sy)
          const sw = a.lineWidth * viewport.scale
          if (draft.kind === 'pen') return <polyline points={draft.points.map((p) => p.join(',')).join(' ')} fill="none" stroke={stroke} strokeWidth={sw} strokeLinecap="round" strokeLinejoin="round" />
          if (draft.kind === 'arrow') return <line x1={sx} y1={sy} x2={ex} y2={ey} stroke={stroke} strokeWidth={sw} strokeLinecap="round" />
          if (draft.kind === 'ellipse') return <ellipse cx={x + w / 2} cy={y + h / 2} rx={w / 2} ry={h / 2} fill="none" stroke={stroke} strokeWidth={sw} />
          if (draft.kind === 'highlight') return <rect x={x} y={y} width={w} height={h} fill={css(a.highlightColor)} opacity={0.45} />
          return <rect x={x} y={y} width={w} height={h} fill="none" stroke={stroke} strokeWidth={sw} />
        })()}
      </svg>
      {ins.editing?.page === index && <TextEditor scale={viewport.scale} />}
      {ins.line?.page === index && <LineEditor />}
    </div>
  )
}

export function EditBar() {
  const a = useStore(annotate)
  const button = (title: string, icon: string, active: boolean, shortcut: string, action: () => void) => (
    <button className={`sub-tool${active ? ' on' : ''}`} onClick={action} data-tip={shortcut ? `${title} · ${shortcut}` : title} aria-label={title} aria-pressed={active}><Icon name={icon} size={17} /></button>
  )
  return (
    <div className="edit-bar">
      {button('Select — click a mark to change or delete it', 'cursorarrow', a.tool === 'select', shortcutLabel('select'), () => annotate.set({ tool: 'select' }))}
      {button('Highlight — drag across text', 'highlighter', a.tool === 'highlight', shortcutLabel('highlight', 0), () => annotate.set({ tool: 'highlight', selected: null }))}
      {button('Comment — click where it goes', 'text.bubble', a.tool === 'note', shortcutLabel('note'), () => annotate.set({ tool: 'note', selected: null }))}
      <span className="vr" />
      {button('Rectangle', 'rectangle', a.tool === 'rectangle', shortcutLabel('rectangle'), () => annotate.set({ tool: 'rectangle', selected: null }))}
      {button('Ellipse', 'circle', a.tool === 'ellipse', shortcutLabel('ellipse'), () => annotate.set({ tool: 'ellipse', selected: null }))}
      {button('Arrow', 'arrow.up.right', a.tool === 'arrow', shortcutLabel('arrow'), () => annotate.set({ tool: 'arrow', selected: null }))}
      {button('Draw', 'pencil.tip', a.tool === 'pen', shortcutLabel('pen'), () => annotate.set({ tool: 'pen', selected: null }))}
    </div>
  )
}

const hints: Record<AnnotTool, string> = {
  highlight: 'Drag across text to mark it. On scanned pages without text, drag over the area to mark.',
  note: 'Click where the comment goes, then type it below.',
  rectangle: 'Drag on the page to draw the shape. Use Select to move it.', ellipse: 'Drag on the page to draw the shape. Use Select to move it.', arrow: 'Drag on the page to draw the shape. Use Select to move it.',
  pen: 'Draw with the mouse, pen or touchpad. Each stroke is kept.',
  edittext: 'Click a line of text.', text: 'Click on the page and type.', image: 'Click where the picture goes.', redact: 'Drag across the text to remove.',
  select: 'Click a mark to select it. Shapes, drawings and comments can be dragged; highlights stay on their text. Press Delete to remove the selection.'
}

export function AnnotatePanel() {
  const a = useStore(annotate)
  const { settings } = useStore(app)
  const s = useStore(pdf)
  const marks = useMarks()
  const selected = marks.find((m) => m.id === a.selected) ?? null
  const [pickerOpen, setPickerOpen] = useState(false)
  const [comment, setComment] = useState('')
  const commentTimer = useRef<number>(0)
  useEffect(() => { setComment(selected?.contents ?? '') }, [selected?.id]) // eslint-disable-line react-hooks/exhaustive-deps
  const marking = a.tool === 'highlight' || isTextMark(selected?.type)
  const lines = ['rectangle', 'ellipse', 'arrow', 'pen'].includes(a.tool) || ['Square', 'Circle', 'Line', 'Ink'].includes(selected?.type ?? '')
  const setColor = (c: RGBA) => {
    annotate.set({ color: c })
    if (selected && !isTextMark(selected.type)) void changeMark(selected, { color: rgb(c), opacity: c.a }, 'Colour changed.')
  }
  const setHighlight = (c: RGBA) => {
    annotate.set({ highlightColor: c })
    if (selected && isTextMark(selected.type)) void changeMark(selected, { color: rgb(c), opacity: c.a }, 'Colour changed.')
  }
  const setWidth = (w: number) => {
    annotate.set({ lineWidth: w })
    if (selected && ['Square', 'Circle', 'Line', 'Ink'].includes(selected.type)) void changeMark(selected, { width: w }, 'Line width changed.')
  }
  const typeComment = (text: string) => {
    setComment(text)
    window.clearTimeout(commentTimer.current)
    const mark = selected
    if (mark) commentTimer.current = window.setTimeout(() => void changeMark(mark, { contents: text }, 'Comment saved.'), 600)
  }
  const custom = [...swatches, ...parseSaved(settings.savedColors)]
  return (
    <aside className="pdf-side">
      <h3>Annotate</h3>
      <span className="caption">{hints[a.tool]}</span>
      {selected && <span className="row" style={{ fontWeight: 500 }}><Icon name="checkmark.circle" size={15} />Selected: {markKind(selected.type)}</span>}
      {marking ? <>
        {!selected && <Segmented label="Mark style" value={a.markStyle} onChange={(v) => annotate.set({ markStyle: v })}
          options={[{ value: 0, label: 'Highlight' }, { value: 1, label: 'Underline' }, { value: 2, label: 'Strikethrough' }]} />}
        <span className="headline">Colour</span>
        <div className="row" style={{ gap: 10 }}>
          {highlightSwatches.map((c) => <button key={hex(c)} className="swatch-button" onClick={() => setHighlight(c)} aria-label={`Mark colour ${hex(c)}`}><Swatch color={c} size={26} /></button>)}
        </div>
      </> : <>
        <span className="headline">Colour</span>
        <div className="swatch-grid">
          {custom.map((c, i) => <button key={i} className="swatch-button" onClick={() => setColor(c)} aria-label={`Use colour ${hex(c, true)}`}><Swatch color={c} size={24} /></button>)}
          <button className="swatch-add" onClick={() => setPickerOpen(!pickerOpen)} data-tip="Custom colour…" aria-label="Custom colour"><Icon name="plus" size={12} /></button>
        </div>
        {pickerOpen && <ColorGridPicker color={a.color} onChange={setColor} saved={settings.savedColors} onSaved={(v) => void updateSettings({ savedColors: v })} />}
      </>}
      {lines && <>
        <span className="headline">Line width</span>
        <div className="row"><Range label="Line width" value={a.lineWidth} min={1} max={12} step={0.5} onChange={setWidth} /><span className="mono" style={{ width: 48, textAlign: 'right' }}>{a.lineWidth} pt</span></div>
      </>}
      {selected?.type === 'Text' && <>
        <span className="headline">Comment</span>
        <textarea className="field" rows={5} value={comment} onChange={(e) => typeComment(e.target.value)} aria-label="Comment text" autoFocus />
      </>}
      {selected && <button className="btn destructive" style={{ alignSelf: 'flex-start' }} onClick={() => void deleteSelected(marks)}>Delete selected mark</button>}
      <hr className="divider" />
      <div className="row" style={{ gap: 18 }}>
        <button className="btn plain icon" disabled={!s.undo.length || s.busy} onClick={() => undoRedo(true)} data-tip="Undo · Ctrl+Z" aria-label="Undo"><Icon name="arrow.uturn.backward" size={19} /></button>
        <button className="btn plain icon" disabled={!s.redo.length || s.busy} onClick={() => undoRedo(false)} data-tip="Redo · Ctrl+Y" aria-label="Redo"><Icon name="arrow.uturn.forward" size={19} /></button>
      </div>
    </aside>
  )
}

/** Ctrl+Alt shortcuts pick a tool from any PDF tab (and open Annotate); Delete removes the selected mark. */
export function useAnnotateShortcuts(openAnnotate: () => void, marks: Mark[]) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement)?.closest?.('input, textarea, select')
      if (e.ctrlKey && e.altKey && !e.shiftKey && !typing) {
        const entry = shortcuts.find((s) => s.key === e.key.toUpperCase())
        if (!entry || !pdf.get().count) return
        e.preventDefault()
        openAnnotate(); insertState.set({ tab: 'annotate' })
        annotate.set({ tool: entry.tool, ...(entry.style !== undefined ? { markStyle: entry.style } : {}), selected: entry.tool === 'select' ? annotate.get().selected : null })
      } else if ((e.key === 'Delete' || e.key === 'Backspace') && !typing && annotate.get().selected && pdf.get().tool === 'edit') {
        e.preventDefault(); void deleteSelected(marks)
      } else if (e.key === 'Escape' && annotate.get().selected) annotate.set({ selected: null })
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [openAnnotate, marks])
}
