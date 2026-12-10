// PDF Tools workspace (PDFWorkspaceView): Merge & Organize, Compress and Convert, with Save at the bottom centre.
import { useCallback, useEffect, useMemo, useRef, useState, type DragEvent } from 'react'
import { app, ask, updateSettings, useStore } from '../../store'
import { formatBytes } from '../../api'
import { Icon } from '../../icons'
import { DropArea, Range, Segmented, Spinner, Toggle, droppedPaths } from '../../ui'
import {
  applyRange, clearDocument, closeDocument, compressPreview, convertTargets, deletePages, exportSplit, importDocument, indices, movePage, pdf, pdfAdd, pdfChoose,
  rotatePages, runConvert, saveAs, undoRedo, type PdfTool
} from './model'
import { forgetVersions, pageImage, pageSizes } from './render'
import { AnnotatePanel, EditBar, PageOverlay, annotate, useAnnotateShortcuts, useMarks } from './Annotate'
import { EditTextPanel, InsertBar, InsertPanel } from './Insert'
import { insertState } from './insertState'

const tools: { id: PdfTool; title: string; icon: string }[] = [
  { id: 'edit', title: 'Edit', icon: 'square.and.pencil' },
  { id: 'organize', title: 'Merge & Organize', icon: 'square.grid.2x2' },
  { id: 'compress', title: 'Compress', icon: 'arrow.down.right.and.arrow.up.left' },
  { id: 'convert', title: 'Convert', icon: 'arrow.triangle.2.circlepath' }
]
const presets = [{ quality: 0.5, resolution: 96, maxSide: 1800 }, { quality: 0.65, resolution: 144, maxSide: 2400 }, { quality: 0.85, resolution: 300, maxSide: 6000 }]

function usePageUrl(key: string, data: Uint8Array | null, index: number, width: number, visible = true): string | null {
  const [url, setUrl] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    // The previous picture stays until the new one is ready, so edits never flash an empty page.
    if (data && visible && width > 0) void pageImage(key, data, index, width).then((u) => { if (live) setUrl(u) }).catch(() => undefined)
    return () => { live = false }
  }, [key, data, index, width, visible])
  return url
}

function useVisible<T extends Element>(): [React.RefObject<T | null>, boolean] {
  const ref = useRef<T>(null)
  const [visible, setVisible] = useState(false)
  useEffect(() => {
    if (!ref.current) return
    const observer = new IntersectionObserver(([entry]) => { if (entry.isIntersecting) setVisible(true) }, { rootMargin: '400px' })
    observer.observe(ref.current)
    return () => observer.disconnect()
  }, [])
  return [ref, visible]
}

const versionKey = (revision: number, compressed = false) => `${compressed ? 'c' : 'd'}${revision}`

function PageCard({ index, onDragOverIndex, dropBefore }: { index: number; onDragOverIndex: (i: number | null) => void; dropBefore: boolean }) {
  const s = useStore(pdf)
  const [ref, visible] = useVisible<HTMLDivElement>()
  const url = usePageUrl(versionKey(s.revision), s.bytes, index, 150, visible)
  const selected = s.selection.includes(index)
  const [dragging, setDragging] = useState(false)
  const click = (e: React.MouseEvent) => {
    const sel = s.selection
    if (e.ctrlKey || e.metaKey) pdf.set({ selection: selected ? sel.filter((i) => i !== index) : [...sel, index] })
    else if (e.shiftKey && sel.length) { const from = Math.min(sel[sel.length - 1], index), to = Math.max(sel[sel.length - 1], index); pdf.set({ selection: Array.from({ length: to - from + 1 }, (_, k) => from + k) }) }
    else pdf.set({ selection: [index] })
  }
  return (
    <div ref={ref} className={`page-card${selected ? ' on' : ''}${dragging ? ' dragging' : ''}${dropBefore ? ' drop-before' : ''}`} onClick={click} role="button" aria-label={`Page ${index + 1}`} aria-pressed={selected}
      draggable={!s.busy} onDragStart={(e) => { e.dataTransfer.setData('text/wizlab-page', String(index)); e.dataTransfer.effectAllowed = 'move'; setDragging(true) }}
      onDragEnd={() => { setDragging(false); onDragOverIndex(null) }}
      onDragOver={(e) => { if (e.dataTransfer.types.includes('text/wizlab-page')) { e.preventDefault(); onDragOverIndex(index) } }}
      onDrop={(e) => { const from = e.dataTransfer.getData('text/wizlab-page'); if (from !== '') { e.preventDefault(); e.stopPropagation(); onDragOverIndex(null); void movePage(Number(from), index) } }}>
      <div className="sheet">{url ? <img src={url} alt="" draggable={false} /> : <Spinner small />}</div>
      <span>{index + 1}</span>
    </div>
  )
}

function OrganizeGrid() {
  const s = useStore(pdf)
  const [over, setOver] = useState<number | null>(null)
  return (
    <div className="page-grid" onDragLeave={(e) => { if (e.currentTarget === e.target) setOver(null) }}>
      {Array.from({ length: s.count }, (_, i) => <PageCard key={i} index={i} dropBefore={over === i} onDragOverIndex={setOver} />)}
      <button className={`add-tile${over === s.count ? ' drop-before' : ''}`} disabled={s.busy} onClick={() => void pdfChoose()} data-tip="Add PDFs at the end · drop pages here to move them to the end"
        onDragOver={(e) => { if (e.dataTransfer.types.includes('text/wizlab-page')) { e.preventDefault(); setOver(s.count) } }}
        onDrop={(e) => { const from = e.dataTransfer.getData('text/wizlab-page'); if (from !== '') { e.preventDefault(); e.stopPropagation(); setOver(null); void movePage(Number(from), s.count) } }}>
        <Icon name="plus" size={22} />Add PDF
      </button>
    </div>
  )
}

/** Continuous pages, fitted to the width at zoom 1 — the reading view used by Compress and Convert. */
function Viewer({ data, versionKey: key, zoom, onFit, scrollRef, onScroll, pageRefs, editing = false }: {
  data: Uint8Array; versionKey: string; zoom: number; onFit: (width: number, height: number, pages: { width: number; height: number }[]) => void
  scrollRef?: React.RefObject<HTMLDivElement | null>; onScroll?: (e: React.UIEvent<HTMLDivElement>) => void; pageRefs?: React.MutableRefObject<(HTMLDivElement | null)[]>; editing?: boolean
}) {
  const [sizes, setSizes] = useState<{ width: number; height: number }[]>([])
  const local = useRef<HTMLDivElement>(null)
  const box = scrollRef ?? local
  useEffect(() => {
    let live = true
    void pageSizes(key, data).then((p) => { if (live) setSizes(p) }).catch(() => undefined)
    return () => { live = false }
  }, [key, data])
  useEffect(() => {
    if (!box.current || !sizes.length) return
    const el = box.current
    const report = () => onFit(el.clientWidth, el.clientHeight, sizes)
    report()
    const observer = new ResizeObserver(report)
    observer.observe(el)
    return () => observer.disconnect()
  }, [sizes]) // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <div className="viewer" ref={box} onScroll={onScroll}>
      {sizes.map((size, i) => <ViewerPage key={i} data={data} versionKey={key} index={i} width={Math.round(size.width * zoom)} height={Math.round(size.height * zoom)} editing={editing} refFn={(el) => { if (pageRefs) pageRefs.current[i] = el }} />)}
    </div>
  )
}

function ViewerPage({ data, versionKey: key, index, width, height, refFn, editing }: { data: Uint8Array; versionKey: string; index: number; width: number; height: number; refFn: (el: HTMLDivElement | null) => void; editing: boolean }) {
  const [ref, visible] = useVisible<HTMLDivElement>()
  const bucket = Math.max(50, Math.ceil(width / 100) * 100)
  const url = usePageUrl(key, data, index, bucket, visible)
  return (
    <div ref={(el) => { ref.current = el; refFn(el) }} className="page-img" style={{ width, height }} data-page={index}>
      {url ? <img src={url} alt={`Page ${index + 1}`} draggable={false} /> : <Spinner small />}
      {editing && visible && <PageOverlay index={index} width={width} data={data} versionKey={key} />}
    </div>
  )
}

function Thumbnails({ onGo }: { onGo: (index: number) => void }) {
  const s = useStore(pdf)
  return (
    <div className="thumbs">
      {Array.from({ length: s.count }, (_, i) => <Thumb key={i} index={i} onGo={onGo} />)}
    </div>
  )
}
function Thumb({ index, onGo }: { index: number; onGo: (index: number) => void }) {
  const s = useStore(pdf)
  const [ref, visible] = useVisible<HTMLButtonElement>()
  const url = usePageUrl(versionKey(s.revision), s.bytes, index, 140, visible)
  const on = s.selection.includes(index)
  return (
    <button ref={ref} className={`thumb${on ? ' on' : ''}`} aria-label={`Page ${index + 1}`}
      onClick={(e) => { if (e.ctrlKey || e.metaKey) pdf.set({ selection: on ? s.selection.filter((i) => i !== index) : [...s.selection, index] }); else pdf.set({ selection: [index] }); onGo(index) }}>
      <div className="sheet">{url ? <img src={url} alt="" /> : <Spinner small />}</div>
      <span>{index + 1}</span>
    </button>
  )
}

function SplitPanel({ onClose }: { onClose: () => void }) {
  const s = useStore(pdf)
  return (
    <div className="popover split-pop" onClick={(e) => e.stopPropagation()}>
      <div className="row"><strong style={{ fontSize: 14 }}>Split into separate PDFs</strong><span className="spacer" /><button className="btn plain icon" onClick={onClose} aria-label="Close"><Icon name="xmark" size={14} /></button></div>
      <input className="field" placeholder="Pages: 1-3, 5" value={s.range} onChange={(e) => pdf.set({ range: e.target.value })} onKeyDown={(e) => { if (e.key === 'Enter') applyRange() }} />
      <div className="row"><button className="btn" onClick={applyRange}>Select range</button><button className="btn" onClick={() => pdf.set({ selection: Array.from({ length: s.count }, (_, i) => i) })}>All</button><button className="btn" onClick={() => pdf.set({ selection: [] })}>Clear</button></div>
      <span className="caption">{indices(s).length} pages to export</span>
      <Toggle label="Split into named groups" checked={s.groupedSplit} onChange={(v) => pdf.set({ groupedSplit: v })} />
      {s.groupedSplit && <>
        <input className="field" placeholder="1-3, 4-8" value={s.groupRanges} onChange={(e) => pdf.set({ groupRanges: e.target.value })} />
        <textarea className="field" rows={3} value={s.groupNames} onChange={(e) => pdf.set({ groupNames: e.target.value })} aria-label="Output names" />
        <span className="caption">Optional output names, one per line</span>
      </>}
      <button className="primary" disabled={s.busy} onClick={() => { onClose(); void exportSplit() }}>Export split PDFs</button>
    </div>
  )
}

function CompressionPanel({ schedule }: { schedule: () => void }) {
  const s = useStore(pdf)
  const { settings } = useStore(app)
  const set = (patch: Parameters<typeof updateSettings>[0]) => { void updateSettings({ ...patch, pdfCompressPreset: 3 }); pdf.set({ compressed: null, showCompressed: false }); schedule() }
  const saved = s.compressed && s.originalBytes ? Math.max(0, 1 - s.compressed.length / s.originalBytes) : 0
  return (
    <aside className="pdf-side">
      <h3>Compression</h3>
      <Segmented label="Compression preset" value={settings.pdfCompressPreset} onChange={(v) => {
        const p = presets[v]
        void updateSettings(p ? { pdfCompressPreset: v, pdfCompressQuality: p.quality, pdfCompressResolution: p.resolution, pdfCompressMaxSide: p.maxSide } : { pdfCompressPreset: v })
        pdf.set({ compressed: null, showCompressed: false }); schedule()
      }} options={[{ value: 0, label: 'Smallest' }, { value: 1, label: 'Balanced' }, { value: 2, label: 'High' }, { value: 3, label: 'Custom' }]} />
      <div className="col" style={{ gap: 6 }}>
        <span className="headline">Image quality</span>
        <div className="row"><Range label="Image quality" value={settings.pdfCompressQuality} min={0.3} max={0.95} step={0.05} onChange={(v) => set({ pdfCompressQuality: v })} /><span className="mono" style={{ width: 44, textAlign: 'right' }}>{Math.round(settings.pdfCompressQuality * 100)}%</span></div>
      </div>
      <div className="col" style={{ gap: 6 }}>
        <span className="headline">Image resolution</span>
        <Segmented label="Image resolution" value={settings.pdfCompressResolution} onChange={(v) => set({ pdfCompressResolution: v })} options={[72, 96, 144, 200, 300].map((v) => ({ value: v, label: String(v) }))} />
        <span className="caption">dots per inch for photos and scans</span>
      </div>
      {settings.pdfCompressPreset === 3 && (
        <div className="row"><span style={{ flex: 1 }}>Largest image side: {settings.pdfCompressMaxSide} px</span>
          <button className="btn icon" aria-label="Smaller" onClick={() => set({ pdfCompressMaxSide: Math.max(600, settings.pdfCompressMaxSide - 200) })}><Icon name="minus" size={13} /></button>
          <button className="btn icon" aria-label="Larger" onClick={() => set({ pdfCompressMaxSide: Math.min(8000, settings.pdfCompressMaxSide + 200) })}><Icon name="plus" size={13} /></button>
        </div>
      )}
      <hr className="divider" />
      {s.busy ? <div className="row muted"><Spinner small />Compressing…</div> : s.compressed && s.originalBytes ? (
        <div className="col" style={{ gap: 8 }}>
          <strong className="mono" style={{ fontSize: 14 }}>{formatBytes(s.originalBytes)} → {formatBytes(s.compressed.length)}</strong>
          <div className="progress"><span style={{ width: `${(1 - saved) * 100}%` }} /></div>
          <span className="muted">{saved > 0.005 ? `${Math.round(saved * 100)}% smaller` : 'Already as small as these settings allow'}</span>
        </div>
      ) : (
        <div className="col" style={{ gap: 10 }}>
          <span className="muted">Change a setting or press Preview to see the result.</span>
          <button className="btn" style={{ alignSelf: 'flex-start' }} disabled={!s.count} onClick={() => void compressPreview()}>Preview compression</button>
        </div>
      )}
      <Toggle label="Save the compressed version" checked={s.showCompressed} disabled={!s.compressed} onChange={(v) => pdf.set({ showCompressed: v })} />
      <span className="caption">Photos and scans are re-encoded as JPEG at this quality and resolution. Text and vector graphics stay sharp. Save writes a copy; the original file is not changed.</span>
    </aside>
  )
}

function ConvertPanel() {
  const s = useStore(pdf)
  const target = convertTargets.find((t) => t.id === s.convertTarget)!
  const isImage = 'image' in target
  return (
    <aside className="pdf-side">
      <h3>Convert</h3>
      {s.count > 0 && <>
        <span className="headline">From this PDF</span>
        <div className="target-list" role="radiogroup" aria-label="Convert to">
          {convertTargets.map((t) => (
            <button key={t.id} role="radio" aria-checked={t.id === s.convertTarget} className={t.id === s.convertTarget ? 'on' : ''} onClick={() => pdf.set({ convertTarget: t.id })}>
              <Icon name={t.icon} size={15} />{t.label}<span className="spacer" />{t.id === s.convertTarget && <span className="check"><Icon name="checkmark" size={14} /></span>}
            </button>
          ))}
        </div>
        <Segmented label="Pages" value={s.convertSelected && s.selection.length > 0} disabled={!s.selection.length} onChange={(v) => pdf.set({ convertSelected: v })} options={[{ value: false, label: 'All pages' }, { value: true, label: 'Selected pages' }]} />
        {!isImage && <Toggle label="Read scanned pages with OCR" checked={s.convertOcr} onChange={(v) => pdf.set({ convertOcr: v })} />}
        <span className="caption">{isImage ? 'One image per page, saved in a folder you choose.' : 'The text and its fonts are kept as flowing text; page layout and pictures are not carried over.'}</span>
        <hr className="divider" />
      </>}
      <span className="headline">Into PDF</span>
      <button className="btn" style={{ alignSelf: 'flex-start' }} disabled={s.busy} onClick={() => void importDocument()}><Icon name="doc.badge.plus" />Word, RTF, text or web page…</button>
      <button className="btn" style={{ alignSelf: 'flex-start' }} disabled={s.busy} onClick={() => void pdfChoose(true)}><Icon name="photo.badge.plus" />Images…</button>
      <span className="caption">The new pages are added to this PDF. Use Merge &amp; Organize to arrange them.</span>
    </aside>
  )
}

export function Workspace() {
  const s = useStore(pdf)
  const { pdfFocus } = useStore(app)
  const [showPages, setShowPages] = useState(true)
  const [splitOpen, setSplitOpen] = useState(false)
  const [zoom, setZoom] = useState(1)
  const [fit, setFit] = useState<{ width: number; height: number; pages: { width: number; height: number }[] } | null>(null)
  const [page, setPage] = useState(1)
  const [pageField, setPageField] = useState('1')
  const viewerBox = useRef<HTMLDivElement>(null)
  const pageRefs = useRef<(HTMLDivElement | null)[]>([])
  const compareA = useRef<HTMLDivElement>(null), compareB = useRef<HTMLDivElement>(null)
  const compressTimer = useRef<number>(0)
  const tool = s.tool
  const comparing = tool === 'compress' && s.showCompressed && !!s.compressed
  const autoFit = useRef(true)

  useEffect(() => { forgetVersions([versionKey(s.revision), versionKey(s.revision, true)]) }, [s.revision])
  useEffect(() => { autoFit.current = true }, [s.revision, tool])
  const schedule = useCallback(() => {
    window.clearTimeout(compressTimer.current)
    compressTimer.current = window.setTimeout(() => { const p = pdf.get(); if (p.tool === 'compress' && p.count > 0 && !p.busy) void compressPreview() }, 600)
  }, [])
  const select = (id: PdfTool) => { pdf.set({ tool: id, showCompressed: id === 'compress' && !!pdf.get().compressed }); if (id !== 'edit') annotate.set({ selected: null }) }
  const marks = useMarks()
  const ins = useStore(insertState)
  const openAnnotate = useCallback(() => { if (pdf.get().tool !== 'edit') pdf.set({ tool: 'edit', showCompressed: false }) }, [])
  useAnnotateShortcuts(openAnnotate, marks)
  const onFit = useCallback((width: number, height: number, pages: { width: number; height: number }[]) => {
    setFit({ width, height, pages })
    if (autoFit.current && pages.length) { setZoom(Math.max(0.1, Math.min(4, (width - 48) / Math.max(...pages.map((p) => p.width))))); autoFit.current = false }
  }, [])
  const fitWidth = () => { if (fit?.pages.length) setZoom(Math.max(0.1, Math.min(4, (fit.width - 48) / Math.max(...fit.pages.map((p) => p.width))))) }
  const fitPage = () => { if (fit?.pages.length) { const p = fit.pages[Math.max(0, page - 1)] ?? fit.pages[0]; setZoom(Math.max(0.1, Math.min(4, Math.min((fit.width - 48) / p.width, (fit.height - 120) / p.height)))) } }
  const go = (index: number) => {
    const target = Math.max(0, Math.min(s.count - 1, index))
    pageRefs.current[target]?.scrollIntoView({ behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth', block: 'start' })
    setPage(target + 1); setPageField(String(target + 1))
  }
  const onViewerScroll = (e: React.UIEvent<HTMLDivElement>) => {
    const box = e.currentTarget
    const middle = box.scrollTop + box.clientHeight / 3
    let current = 1
    pageRefs.current.forEach((el, i) => { if (el && el.offsetTop <= middle) current = i + 1 })
    if (current !== page) { setPage(current); setPageField(String(current)) }
    if (comparing) { const other = box === compareA.current ? compareB.current : compareA.current; if (other && Math.abs(other.scrollTop - box.scrollTop) > 2) other.scrollTop = box.scrollTop }
  }

  // Keyboard shortcuts (Ctrl instead of ⌘).
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement)?.closest?.('input, textarea, select')
      const k = e.key.toLowerCase()
      if (e.ctrlKey && !e.altKey) {
        if (k === 'o' && !e.shiftKey) { e.preventDefault(); void pdfChoose() }
        else if (k === 's' && e.shiftKey) { e.preventDefault(); void saveAs() }
        else if (k === 'z' && !typing) { e.preventDefault(); undoRedo(!e.shiftKey) }
        else if (k === 'y' && !typing) { e.preventDefault(); undoRedo(false) }
        else if (k === 'f' && e.shiftKey) { e.preventDefault(); app.set({ pdfFocus: !app.get().pdfFocus }) }
        else if (k === 'a' && !typing && pdf.get().tool === 'organize') { e.preventDefault(); pdf.set({ selection: Array.from({ length: pdf.get().count }, (_, i) => i) }) }
        else if (['2', '3', '4'].includes(k)) { e.preventDefault(); select(tools[Number(k) - 1].id) }
      } else if ((k === 'delete' || k === 'backspace') && !typing && pdf.get().tool === 'organize' && pdf.get().selection.length) { e.preventDefault(); void deletePages() }
      else if (k === 'escape') setSplitOpen(false)
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [])

  const newDocument = async () => {
    if (!s.count) return
    const choice = await ask('Start a new document?', 'Unsaved workspace changes will be discarded.', [{ label: 'New document', role: 'destructive' }, { label: 'Cancel', role: 'cancel' }])
    if (choice === 0) clearDocument()
  }
  const onDrop = (e: DragEvent) => {
    if (!e.dataTransfer.types.includes('Files')) return
    e.preventDefault()
    const paths = droppedPaths(e)
    if (paths.length) void pdfAdd(paths)
  }
  const primary = (
    <button className="save" disabled={!s.count || s.busy} onClick={() => void (tool === 'convert' ? runConvert() : saveAs())}
      data-tip={tool === 'convert' ? `Convert to ${convertTargets.find((t) => t.id === s.convertTarget)!.label}` : 'Save a copy · Ctrl+Shift+S. The original file is not overwritten.'}>
      <Icon name={tool === 'convert' ? 'arrow.triangle.2.circlepath' : 'square.and.arrow.down'} size={15} />{tool === 'convert' ? 'Convert' : tool === 'organize' ? 'Save PDF' : 'Save'}
    </button>
  )
  const navigator = (
    <div className="dock">
      <button onClick={() => go(page - 2)} disabled={page <= 1} data-tip="Previous page" aria-label="Previous page"><Icon name="chevron.up" /></button>
      <button onClick={() => go(page)} disabled={page >= s.count} data-tip="Next page" aria-label="Next page"><Icon name="chevron.down" /></button>
      <input className="field" value={pageField} aria-label="Page number" onChange={(e) => setPageField(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') { const n = Number(pageField); if (Number.isFinite(n)) go(n - 1); else setPageField(String(page)) } }} />
      <span className="mono">/ {s.count}</span>
      <span className="sep" />
      <button onClick={() => setZoom((z) => Math.max(0.1, z / 1.2))} data-tip="Zoom out · Ctrl+-" aria-label="Zoom out"><Icon name="minus.circle" /></button>
      <button onClick={() => setZoom((z) => Math.min(4, z * 1.2))} data-tip="Zoom in · Ctrl++" aria-label="Zoom in"><Icon name="plus.circle" /></button>
      <span className="zoom mono">{Math.round(zoom * 100)}%</span>
      <button onClick={fitWidth} data-tip="Fit width" aria-label="Fit width"><Icon name="arrow.left.and.right" /></button>
      <button onClick={fitPage} data-tip="Fit page" aria-label="Fit page"><Icon name="doc.viewfinder" /></button>
      <span className="sep" />
      {primary}
    </div>
  )
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!e.ctrlKey || pdf.get().tool === 'organize') return
      if (e.key === '=' || e.key === '+') { e.preventDefault(); setZoom((z) => Math.min(4, z * 1.2)) }
      else if (e.key === '-') { e.preventDefault(); setZoom((z) => Math.max(0.1, z / 1.2)) }
      else if (e.key === '0') { e.preventDefault(); fitPage() }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  })
  const showThumbs = s.count > 0 && tool !== 'organize' && !pdfFocus && showPages
  const doc = useMemo(() => s.bytes, [s.bytes])
  return (
    <div className="pdf" onDragOver={(e) => { if (e.dataTransfer.types.includes('Files')) e.preventDefault() }} onDrop={onDrop} onClick={() => setSplitOpen(false)}>
      <div className="pdf-toolbar">
        <div className="pdf-tools" role="tablist" aria-label="PDF tools">
          {tools.map((t) => (
            <button key={t.id} role="tab" aria-selected={tool === t.id} className={tool === t.id ? 'on' : ''} onClick={() => select(t.id)} data-tip={t.title} aria-label={t.title}>
              <Icon name={t.icon} size={15} />
            </button>
          ))}
        </div>
        {tool !== 'organize' && <button className="btn plain icon" style={{ color: showPages ? 'var(--accent)' : 'var(--secondary)' }} onClick={() => setShowPages(!showPages)} data-tip={showPages ? 'Hide thumbnails' : 'Show thumbnails'} aria-label="Toggle thumbnails"><Icon name="sidebar.left" size={18} /></button>}
        {tool === 'edit' && (
          <div className="edit-tabs" role="tablist" aria-label="Edit">
            <button role="tab" aria-selected={ins.tab === 'annotate'} className={ins.tab === 'annotate' ? 'on' : ''} onClick={() => { insertState.set({ tab: 'annotate', editing: null, line: null }); annotate.set({ tool: 'select', selected: null }) }}><Icon name="highlighter" size={16} />Annotate</button>
            <button role="tab" aria-selected={ins.tab === 'insert'} className={ins.tab === 'insert' ? 'on' : ''} onClick={() => { insertState.set({ tab: 'insert', line: null }); annotate.set({ tool: 'text', selected: null }) }}><Icon name="plus.rectangle.on.rectangle" size={16} />Insert</button>
            <button role="tab" aria-selected={ins.tab === 'editText'} className={ins.tab === 'editText' ? 'on' : ''} onClick={() => { insertState.set({ tab: 'editText', editing: null }); annotate.set({ tool: 'edittext', selected: null }) }}><Icon name="character.cursor.ibeam" size={16} />Edit Text</button>
          </div>
        )}
        <span className="vr" />
        <button className="btn plain icon" disabled={!s.undo.length || s.busy} onClick={() => undoRedo(true)} data-tip="Undo · Ctrl+Z" aria-label="Undo"><Icon name="arrow.uturn.backward" /></button>
        <button className="btn plain icon" disabled={!s.redo.length || s.busy} onClick={() => undoRedo(false)} data-tip="Redo · Ctrl+Y" aria-label="Redo"><Icon name="arrow.uturn.forward" /></button>
        <span className="spacer" />
        <button className="btn plain icon" onClick={() => app.set({ pdfFocus: !pdfFocus })} data-tip="Focus Mode · Ctrl+Shift+F" aria-label="Focus Mode"><Icon name={pdfFocus ? 'arrow.down.right.and.arrow.up.left' : 'arrow.up.left.and.arrow.down.right'} /></button>
        <button className="btn plain icon" disabled={s.busy || !s.count} onClick={() => void newDocument()} data-tip="New document" aria-label="New document"><Icon name="doc.badge.plus" /></button>
        <button className="btn plain icon" disabled={s.busy} onClick={() => void pdfChoose()} data-tip="Add PDF · Ctrl+O" aria-label="Add PDF"><Icon name="plus" /></button>
        {tool === 'compress' && <button className="btn plain icon" disabled={!s.count || s.busy} onClick={() => void compressPreview()} data-tip="Preview compression" aria-label="Preview compression"><Icon name="arrow.triangle.2.circlepath" /></button>}
      </div>
      {tool === 'edit' && s.count > 0 && (ins.tab === 'insert' ? <InsertBar /> : ins.tab === 'editText' ? null : <EditBar />)}
      <div className="pdf-tab-row">
        <div className="pdf-tab">
          <Icon name="doc.text" size={14} />
          <span className="ellipsis">{s.count ? s.name : 'Untitled PDF'}</span>
          {s.hasUnsavedChanges && <span className="dot" aria-label="Unsaved changes" />}
          {s.count > 0 && <button className="btn plain icon" disabled={s.busy} onClick={() => void closeDocument()} data-tip="Close PDF tab" aria-label="Close PDF tab"><Icon name="xmark" size={12} /></button>}
        </div>
        <span className="status ellipsis">{s.busy && <Spinner small />} {s.status}<span className="tertiary" style={{ marginLeft: 10, fontSize: 11 }}>{s.recoveryStatus}</span></span>
      </div>
      <div className="pdf-body">
        {showThumbs && <Thumbnails onGo={go} />}
        <div className="pdf-canvas">
          {!s.count ? (
            <div style={{ padding: 30 }}>
              <DropArea title="Drop PDFs here" detail={tool === 'organize' ? 'Add PDFs to merge them, then drag their pages into order.' : 'Open a PDF to start working.'} symbol="doc.badge.plus" onChoose={() => void pdfChoose()} onAdd={(p) => void pdfAdd(p)} />
            </div>
          ) : tool === 'organize' ? (
            <>
              <OrganizeGrid />
              <div className="dock" onClick={(e) => e.stopPropagation()}>
                <button onClick={() => void pdfChoose()} disabled={s.busy} data-tip="Add PDFs at the end · Ctrl+O"><Icon name="plus" />Add PDF</button>
                <span className="sep" />
                <span className="mono">{s.selection.length ? `${s.selection.length} of ${s.count} selected` : `${s.count} pages`}</span>
                <button onClick={() => void rotatePages()} disabled={!s.selection.length || s.busy} data-tip="Rotate selected pages" aria-label="Rotate selected pages"><Icon name="rotate.right" /></button>
                <button onClick={() => void deletePages()} disabled={!s.selection.length || s.selection.length === s.count || s.busy} data-tip="Delete selected pages" aria-label="Delete selected pages"><Icon name="trash" /></button>
                <button onClick={() => setSplitOpen(!splitOpen)} disabled={s.busy} data-tip="Export pages as separate PDFs"><Icon name="scissors" />Split…</button>
                <span className="sep" />
                {primary}
              </div>
              {splitOpen && <SplitPanel onClose={() => setSplitOpen(false)} />}
            </>
          ) : comparing && s.compressed && doc ? (
            <div className="compare">
              <div className="compare-head"><span>Before · {formatBytes(s.originalBytes)}</span><span>After · {formatBytes(s.compressed.length)}</span></div>
              <div className="compare-body">
                <Viewer data={doc} versionKey={versionKey(s.revision)} zoom={zoom / 2} onFit={() => undefined} scrollRef={compareA} onScroll={onViewerScroll} pageRefs={pageRefs} />
                <Viewer data={s.compressed} versionKey={versionKey(s.revision, true)} zoom={zoom / 2} onFit={() => undefined} scrollRef={compareB} onScroll={onViewerScroll} />
              </div>
              <div className="dock">{primary}</div>
            </div>
          ) : doc ? (
            <>
              <Viewer data={doc} versionKey={versionKey(s.revision)} zoom={zoom} onFit={onFit} scrollRef={viewerBox} onScroll={onViewerScroll} pageRefs={pageRefs} editing={tool === 'edit'} />
              {navigator}
            </>
          ) : null}
        </div>
        {tool === 'edit' && s.count > 0 && (ins.tab === 'insert' ? <InsertPanel /> : ins.tab === 'editText' ? <EditTextPanel /> : <AnnotatePanel />)}
        {tool === 'compress' && s.count > 0 && <CompressionPanel schedule={schedule} />}
        {tool === 'convert' && <ConvertPanel />}
      </div>
    </div>
  )
}
