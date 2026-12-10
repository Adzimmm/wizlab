// Image Splitter: turn a wide image into a seamless carousel (ContentView + Model in Splitter.swift).
import { useEffect, useRef, useState } from 'react'
import { slicePlan } from '@shared/slices'
import { addHistory, alertUser, app, createStore, updateSettings, useStore } from '../store'
import { stemOf, wiz } from '../api'
import { Icon } from '../icons'
import { ProgressBar, Range, Select, useFileDrop, useObjectUrl } from '../ui'

interface SplitterState {
  path: string | null; name: string; width: number; height: number; preview: Uint8Array | null
  mode: 'Slides' | 'Width'; pixelWidth: number; padding: boolean; folderName: string; destination: string | null
  zoom: number; busy: boolean; progress: number; exported: string | null; loading: boolean
}
export const splitter = createStore<SplitterState>({
  path: null, name: '', width: 0, height: 0, preview: null, mode: 'Slides', pixelWidth: 1080, padding: true, folderName: '',
  destination: null, zoom: 1, busy: false, progress: 0, exported: null, loading: false
})

export async function splitterLoad(path: string, name = stemOf(path)): Promise<void> {
  splitter.set({ loading: true })
  try {
    const [{ width, height }, preview] = await Promise.all([wiz.images.dimensions(path), wiz.images.preview(path, 2400)])
    splitter.set({ path, name, width, height, preview: preview.data, folderName: name, exported: null, zoom: 1, loading: false })
    const count = Math.min(Math.max(1, app.get().settings.splitterCount), width)
    if (count !== app.get().settings.splitterCount) void updateSettings({ splitterCount: count })
  } catch {
    splitter.set({ loading: false })
    void alertUser('Something needs attention', 'This image could not be opened.')
  }
}

function Preview() {
  const s = useStore(splitter)
  const { settings } = useStore(app)
  const url = useObjectUrl(s.preview, 'image/png')
  const box = useRef<HTMLDivElement>(null)
  const [size, setSize] = useState({ width: 800, height: 500 })
  useEffect(() => {
    if (!box.current) return
    const observer = new ResizeObserver(([entry]) => setSize({ width: entry.contentRect.width, height: entry.contentRect.height }))
    observer.observe(box.current)
    return () => observer.disconnect()
  }, [])
  const { targeted, props } = useFileDrop((paths) => void splitterLoad(paths[0]), s.busy)
  const choose = async () => { const [path] = await wiz.dialog.open('images', false); if (path) void splitterLoad(path) }
  if (!s.path || !url) {
    return (
      <div ref={box} className={`split-stage${targeted ? ' targeted' : ''}`} {...props}>
        <div className="split-empty">
          <Icon name="rectangle.split.3x1" size={48} strokeWidth={1} />
          <strong style={{ fontSize: 17, fontWeight: 500 }}>Drop your carousel image here</strong>
          <span className="muted">PNG, JPEG, HEIC, TIFF and more</span>
          <button className="btn primary-fill large" onClick={() => void choose()}>Choose Image</button>
          <span className="caption2 tertiary">or paste with Ctrl+Shift+V</span>
        </div>
      </div>
    )
  }
  const plan = slicePlan(s.width, s.height, s.mode, settings.splitterCount, s.pixelWidth, s.padding)
  const fit = Math.min((size.width - 64) / Math.max(plan.width, plan.total), (size.height - 80) / plan.height)
  const scale = Math.max(0.0001, fit) * s.zoom
  const W = Math.max(plan.width, plan.total) * scale, H = plan.height * scale
  return (
    <div ref={box} className={`split-stage${targeted ? ' targeted' : ''}`} {...props}>
      <div style={{ minWidth: '100%', minHeight: '100%', display: 'grid', placeItems: 'center' }}>
        <div className="split-canvas" style={{ width: W, height: H }}>
          <img src={url} alt="Image to split" style={{ width: plan.width * scale, height: H }} />
          {Array.from({ length: plan.count }, (_, i) => {
            const x = (plan.offset + i * plan.tile) * scale
            return (
              <div key={i}>
                {i > 0 && <span className="split-line" style={{ left: x, height: H }} />}
                <span className="split-number" style={{ left: x + 5 }}>{i + 1}</span>
              </div>
            )
          })}
          {!plan.padding && plan.width !== plan.total && <>
            <span className="split-shade" style={{ left: 0, width: plan.offset * scale }} />
            <span className="split-shade" style={{ left: (plan.offset + plan.total) * scale, width: (plan.width - plan.offset - plan.total) * scale }} />
          </>}
        </div>
      </div>
    </div>
  )
}

export function Splitter() {
  const s = useStore(splitter)
  const { settings } = useStore(app)
  useEffect(() => {
    const paste = async (e: KeyboardEvent) => {
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'v') {
        e.preventDefault()
        const path = await wiz.images.paste()
        if (path) void splitterLoad(path, 'Carousel'); else void alertUser('Something needs attention', 'Copy an image first, then paste it here.')
      }
    }
    window.addEventListener('keydown', paste)
    return () => window.removeEventListener('keydown', paste)
  }, [])
  useEffect(() => wiz.images.onSliceProgress((value) => splitter.set({ progress: value })), [])
  const plan = s.path ? slicePlan(s.width, s.height, s.mode, settings.splitterCount, s.pixelWidth, s.padding) : null
  const destination = s.destination ?? settings.outputFolder
  const open = async () => { const [path] = await wiz.dialog.open('images', false); if (path) void splitterLoad(path) }
  const exportSlides = async () => {
    if (!s.path || !plan) return
    const name = s.folderName.trim()
    if (!name || name === '.' || name === '..' || /[\\/:*?"<>|\u0000]/.test(name)) { void alertUser('Something needs attention', 'Enter a folder name without \\ / : * ? " < > | characters.'); return }
    splitter.set({ busy: true, progress: 0, exported: null })
    try {
      const folder = await wiz.images.slices(s.path, plan, settings.splitterFormat === 'JPEG', destination, name)
      splitter.set({ exported: folder })
      await addHistory({ tool: 'Image Splitter', input: s.path, output: folder, result: `Exported ${plan.count} slides`, before: 0, after: 0 })
    } catch (error) {
      void alertUser('Something needs attention', error instanceof Error ? error.message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '') : String(error))
    }
    splitter.set({ busy: false })
  }
  const maxCount = Math.min(100, s.width || 100)
  return (
    <div className="split-layout">
      <div className="split-main">
        <div className="row">
          <div className="col" style={{ gap: 4, flex: 1, minWidth: 0 }}>
            <strong style={{ fontSize: 24, fontWeight: 600 }}>Image Splitter</strong>
            <span className="muted ellipsis">{s.path ? s.name : 'Turn a wide image into a seamless carousel.'}</span>
          </div>
          <button className="btn" disabled={s.busy} onClick={() => void open()}><Icon name="plus" />Open Image</button>
        </div>
        <Preview />
        <div className="row caption">
          {plan && <><span className="mono">{plan.width} × {plan.height} px</span><span>·</span><span>{plan.count} slides</span></>}
          <span className="spacer" />
          <button className="btn plain" onClick={() => splitter.set({ zoom: 1 })} disabled={!s.path}>Fit</button>
          <div style={{ width: 100, display: 'flex' }}><Range label="Zoom" value={s.zoom} min={1} max={5} step={0.05} disabled={!s.path} onChange={(v) => splitter.set({ zoom: v })} /></div>
          <span className="mono" style={{ width: 42 }}>{Math.round(s.zoom * 100)}%</span>
        </div>
      </div>
      <aside className="split-panel">
        <fieldset className="col" style={{ gap: 14, border: 0, padding: 0, margin: 0 }} disabled={!s.path || s.busy}>
          <span className="section-title">Slice settings</span>
          <Select label="Split by" value={s.mode} options={[{ value: 'Slides', label: 'Slide count' }, { value: 'Width', label: 'Target width' }]} onChange={(v) => splitter.set({ mode: v })} />
          {s.mode === 'Slides' ? (
            <label className="row"><span style={{ flex: 1 }}>Slides</span>
              <input className="field" type="number" min={1} max={maxCount} style={{ width: 64, textAlign: 'right' }} value={settings.splitterCount}
                onChange={(e) => void updateSettings({ splitterCount: Math.max(1, Math.min(maxCount, Math.round(Number(e.target.value)) || 1)) })} />
            </label>
          ) : (
            <label className="row"><span style={{ flex: 1 }}>Width (px)</span>
              <input className="field" type="number" min={1} style={{ width: 80 }} value={s.pixelWidth} onChange={(e) => splitter.set({ pixelWidth: Math.max(1, Math.round(Number(e.target.value)) || 1) })} />
            </label>
          )}
          <Select label="Edges" value={s.padding ? 'pad' : 'crop'} options={[{ value: 'pad', label: 'Pad to equal size' }, { value: 'crop', label: 'Crop to equal size' }]} onChange={(v) => splitter.set({ padding: v === 'pad' })} />
          {plan && (
            <div className="split-info">
              <strong>{plan.tile} × {plan.height} px</strong>
              <span className="caption">per slide · {plan.count} files</span>
              {plan.total !== plan.width && <span className="caption">{plan.padding ? `Adds ${plan.total - plan.width} px at the right edge.` : `Crops ${plan.width - plan.total} px across outer edges.`}</span>}
            </div>
          )}
        </fieldset>
        <hr className="divider" />
        <fieldset className="col" style={{ gap: 12, border: 0, padding: 0, margin: 0 }} disabled={s.busy}>
          <span className="section-title">Export</span>
          <span className="caption">Folder name</span>
          <input className="field" placeholder="My carousel" value={s.folderName} onChange={(e) => splitter.set({ folderName: e.target.value })} />
          <button className="btn" style={{ justifyContent: 'flex-start' }} data-tip={destination}
            onClick={async () => { const folder = await wiz.dialog.folder(destination); if (folder) { splitter.set({ destination: folder }); void updateSettings({ outputFolder: folder }) } }}>
            <Icon name="folder" /><span className="ellipsis" style={{ flex: 1, textAlign: 'left' }}>{destination.split(/[\\/]/).pop() || 'Choose save location'}</span><Icon name="chevron.right" size={12} />
          </button>
          <Select label="Format" value={settings.splitterFormat} options={[{ value: 'PNG', label: 'PNG' }, { value: 'JPEG', label: 'JPEG' }]} onChange={(v) => void updateSettings({ splitterFormat: v })} />
          <span className="caption">Slides are saved in a new folder, numbered in order.</span>
        </fieldset>
        <span className="spacer" />
        {s.busy && <ProgressBar value={s.progress} />}
        {s.exported && <button className="btn" style={{ color: 'var(--green)' }} onClick={() => void wiz.shell.open(s.exported!)}><Icon name="checkmark.circle.fill" />Open Folder</button>}
        <button className="primary" disabled={!s.path || s.busy || !s.folderName.trim()} onClick={() => void exportSlides()}>{s.busy ? 'Exporting…' : `Export ${plan?.count ?? 0} Slides`}</button>
      </aside>
    </div>
  )
}
