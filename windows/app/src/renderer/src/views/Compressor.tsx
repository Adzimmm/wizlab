// File Compressor: images or PDFs in batches, with an estimate and a before/after preview (Compressor.swift).
import { useEffect, useState } from 'react'
import type { ImageResult } from '@shared/types'
import { addHistory, app, chooseOutputFolder, createStore, updateSettings, useStore, type Store } from '../store'
import { basename, extOf, formatBytes, percent, wiz, type CompressResult } from '../api'
import { BeforeAfter, BottomBar, Card, Heading, LockNote, ProgressBar, Range, Segmented, Select, StatusBadge, useFileDrop, useImagePreview, useObjectUrl } from '../ui'
import { Icon } from '../icons'
import { renderFirstPage } from './pdf/render'

interface CompressorState {
  files: string[]; results: ImageResult[]; format: 'Auto' | 'JPEG' | 'PNG'; maxEdge: number; busy: boolean; progress: number; status: string
  estimating: boolean; estimatedBefore: number; estimatedAfter: number | null; previewInput: string | null; previewData: Uint8Array | null; stop: boolean
}
const initial = (): CompressorState => ({
  files: [], results: [], format: 'PNG', maxEdge: 0, busy: false, progress: 0, status: 'Add files to get started.',
  estimating: false, estimatedBefore: 0, estimatedAfter: null, previewInput: null, previewData: null, stop: false
})
export const compressors: Record<'Image' | 'PDF', Store<CompressorState>> = { Image: createStore(initial()), PDF: createStore(initial()) }
const imageTypes = ['jpg', 'jpeg', 'png', 'heic', 'heif', 'tif', 'tiff', 'webp', 'bmp']

export function compressorAdd(kind: 'Image' | 'PDF', paths: string[], replace = false, restore?: { format?: string; edge?: number }): void {
  const store = compressors[kind], s = store.get()
  if (s.busy) return
  const accepted = paths.filter((p) => (kind === 'PDF' ? extOf(p) === 'pdf' : imageTypes.includes(extOf(p))))
  const files = replace ? [] : [...s.files]
  for (const p of accepted) if (!files.includes(p)) files.push(p)
  store.set({ files, results: [], estimatedAfter: null, previewData: null, status: `${files.length} files ready.` + (accepted.length < paths.length ? ' Unsupported files skipped.' : '') })
  if (restore?.format && ['Auto', 'JPEG', 'PNG'].includes(restore.format)) store.set({ format: restore.format as CompressorState['format'] })
  if (restore?.edge !== undefined && Number.isFinite(restore.edge)) store.set({ maxEdge: restore.edge })
}

export async function compressorStart(kind: 'Image' | 'PDF', quality: number, screen = app.get().settings.pdfScreen): Promise<void> {
  const store = compressors[kind], s = store.get()
  if (s.busy || !s.files.length) return
  const { format, maxEdge } = s
  store.set({ busy: true, results: [], progress: 0, status: 'Compressing…', stop: false })
  const all: ImageResult[] = []
  for (const [index, path] of s.files.entries()) {
    if (store.get().stop) break
    const result = kind === 'PDF' ? await wiz.pdf.compressFile(path, screen, false) : await wiz.images.compress(path, format, quality, maxEdge, false)
    all.push(result)
    store.set({ results: [...all], progress: (index + 1) / s.files.length, status: `Processed ${index + 1} of ${s.files.length} files…` })
    await addHistory({ tool: kind === 'PDF' ? 'Compress PDF' : 'Compress Images', input: path, output: result.output, result: result.message, before: result.before, after: result.after,
      settings: { format, quality: String(quality), edge: String(maxEdge), screen: String(screen) } })
  }
  const saved = all.filter((r) => r.output).length, failed = all.filter((r) => r.message.startsWith('Error:')).length
  store.set({ busy: false, status: `${store.get().stop ? 'Stopped' : 'Done'}. ${saved} compressed, ${all.length - saved - failed} already compact, ${failed} failed.` })
}

async function estimate(kind: 'Image' | 'PDF', quality: number, screen: boolean): Promise<void> {
  const store = compressors[kind], s = store.get()
  if (s.busy || s.estimating || !s.files.length) return
  store.set({ estimating: true, estimatedAfter: null, previewData: null, status: 'Estimating compressed size…' })
  let before = 0, after = 0, preview: Uint8Array | null = null, first: string | null = null
  for (const path of s.files) {
    const r: CompressResult = kind === 'PDF' ? await wiz.pdf.compressFile(path, screen, true) : await wiz.images.compress(path, s.format, quality, s.maxEdge, true)
    before += r.before
    after += r.message.startsWith('Error:') ? r.before : r.after
    if (!preview && r.preview) { preview = r.preview; first = path }
  }
  store.set({ estimatedBefore: before, estimatedAfter: after, previewInput: first, previewData: preview, estimating: false, status: `Estimate ready for ${s.files.length} files.` })
}

function PdfPreview({ input, output }: { input: string; output: Uint8Array | null }) {
  const [before, setBefore] = useState<string | null>(null), [after, setAfter] = useState<string | null>(null)
  useEffect(() => {
    let live = true, made: string[] = []
    void wiz.files.read(input).then((data) => renderFirstPage(data)).then((u) => { if (live && u) { made.push(u); setBefore(u) } }).catch(() => undefined)
    if (output) void renderFirstPage(output).then((u) => { if (live && u) { made.push(u); setAfter(u) } }).catch(() => undefined)
    return () => { live = false; made.forEach((u) => URL.revokeObjectURL(u)) }
  }, [input, output])
  return <BeforeAfter before={before} after={after} />
}

function ImagePreview({ input, output, outputPath }: { input: string; output?: Uint8Array | null; outputPath?: string | null }) {
  const before = useImagePreview(input, 900), afterFile = useImagePreview(outputPath ?? null, 900)
  const afterBytes = useObjectUrl(output ?? null, extOf(input) === 'png' ? 'image/png' : 'image/jpeg')
  return <BeforeAfter before={before.url} after={outputPath ? afterFile.url : afterBytes} />
}

function CompressorView({ kind }: { kind: 'Image' | 'PDF' }) {
  const store = compressors[kind]
  const m = useStore(store)
  const { settings } = useStore(app)
  const pdf = kind === 'PDF'
  const { targeted, props } = useFileDrop((p) => compressorAdd(kind, p), m.busy)
  const choose = async () => { const paths = await wiz.dialog.open(pdf ? 'pdf' : 'compress', true); if (paths.length) compressorAdd(kind, paths) }
  const before = m.results.reduce((n, r) => n + r.before, 0), after = m.results.reduce((n, r) => n + r.after, 0)
  const firstSaved = m.results.find((r) => r.output)
  const metric = (title: string, value: string) => <div className="metric"><span>{title}</span><strong>{value}</strong></div>
  const report = () => void wiz.history.export('WizLab Compression Report', [['File', 'Before bytes', 'After bytes', 'Status', 'Output'],
    ...m.results.map((r) => [basename(r.input), String(r.before), String(r.after), r.message, r.output ?? '']),
    ['TOTAL', String(before), String(after), `${m.results.filter((r) => r.output).length} saved; ${m.results.filter((r) => r.message.startsWith('Error:')).length} failed`, '']])
  return (
    <div className="content" style={{ animation: 'none' }}>
      <div className="scroll">
        <div className="page w980" style={{ padding: '18px 40px 40px' }}>
          <Heading title="File Compressor" subtitle={pdf ? 'PDF · Smaller files, with selectable text and vector content.' : 'Image · Lighter images for sharing, websites and everyday work.'} icon={pdf ? 'doc.zipper' : 'photo.badge.arrow.down'} />
          <div className="row"><StatusBadge text={m.busy ? 'Processing' : m.results.length ? 'Completed' : 'Ready'} busy={m.busy} done={m.results.length > 0} /><span className="spacer" /><span className="lock-note"><Icon name="lock.shield" size={13} />Processed locally</span></div>
          <fieldset className="form-panel" disabled={m.busy} style={{ margin: 0, padding: 26, gap: 20 }}>
            <button className={`drop-area${targeted ? ' targeted' : ''}`} style={{ flexDirection: 'column', textAlign: 'center', padding: 28, gap: 10 }} onClick={() => void choose()} {...props}>
              <Icon name={pdf ? 'doc.zipper' : 'photo.badge.arrow.down'} size={32} className="" />
              <strong style={{ fontSize: 14 }}>{targeted ? 'Drop to add your files' : pdf ? 'Drop PDFs here or choose files' : 'Drop images here or choose files'}</strong>
              <span className="caption">{pdf ? 'Batch PDF compression · processed on your PC' : 'JPEG · PNG · HEIC · TIFF · WebP · BMP'}</span>
            </button>
            {m.files.length > 0 && <>
              <div className="row"><strong style={{ fontWeight: 500 }}>{m.files.length} files selected</strong><span className="spacer" /><button className="btn" onClick={() => store.set({ files: [], results: [], estimatedAfter: null, previewData: null, status: 'Add files to get started.' })}>Clear</button></div>
              <span className="file-list">{m.files.map(basename).join(' · ')}</span>
            </>}
            <hr className="divider" />
            {pdf ? <>
              <Select label="Compression" value={settings.pdfScreen ? 'screen' : 'high'} options={[{ value: 'screen', label: 'Balanced · screen reading' }, { value: 'high', label: 'Higher quality · 300 dpi' }]} onChange={(v) => void updateSettings({ pdfScreen: v === 'screen' })} />
              <span className="caption">Compresses embedded images. Best results with photo or scanned PDFs. Review image detail before printing.</span>
            </> : <>
              <Select label="Output format" value={m.format} options={['Auto', 'JPEG', 'PNG'].map((f) => ({ value: f as CompressorState['format'], label: f }))} onChange={(v) => store.set({ format: v })} />
              <div className="row"><span>JPEG quality</span><Range label="JPEG quality" value={settings.imageQuality} min={0.1} max={1} step={0.05} disabled={m.format === 'PNG'} onChange={(v) => void updateSettings({ imageQuality: v })} /><span className="mono" style={{ width: 42, textAlign: 'right' }}>{Math.round(settings.imageQuality * 100)}%</span></div>
              <Select label="Longest edge" value={m.maxEdge} options={[{ value: 0, label: 'Original size' }, ...[2560, 1920, 1280, 800].map((v) => ({ value: v, label: `${v} px` }))]} onChange={(v) => store.set({ maxEdge: v })} />
              <span className="caption">Auto preserves transparency as PNG. JPEG uses a white background. PNG is lossless; choose a smaller edge to reduce it further. Image metadata is removed.</span>
            </>}
            <hr className="divider" />
            <div className="row"><div className="col" style={{ gap: 4, flex: 1, minWidth: 0 }}><span className="caption">Save to</span><span className="ellipsis">{settings.outputFolder}</span></div><button className="btn" onClick={() => void chooseOutputFolder()}>Change…</button></div>
          </fieldset>
          {m.files.length > 0 && <div className="row"><button className="btn" disabled={m.estimating || m.busy} onClick={() => void estimate(kind, settings.imageQuality, settings.pdfScreen)}>{m.estimating ? 'Estimating…' : 'Estimate Size & Preview'}</button></div>}
          {m.estimatedAfter !== null && (
            <Card className="pad col" style={{ gap: 16 }}>
              <span className="headline">Compression Preview</span>
              <div className="row" style={{ gap: 24 }}>{metric('Original size', formatBytes(m.estimatedBefore))}{metric('Estimated size', formatBytes(m.estimatedAfter))}{metric('Estimated saving', `${percent(m.estimatedBefore, m.estimatedAfter)}%`)}</div>
              {m.previewInput && (pdf ? <PdfPreview input={m.previewInput} output={m.previewData} /> : <ImagePreview input={m.previewInput} output={m.previewData} />)}
              <span className="caption">Estimate uses the selected settings. Actual output may differ slightly.</span>
            </Card>
          )}
          {m.busy && <ProgressBar value={m.progress} />}
          {m.results.length > 0 && (
            <Card className="pad col" style={{ gap: 14 }}>
              <div className="row"><span className="headline">Results</span><span className="spacer" /><button className="btn" onClick={report}>Export Report</button><button className="btn" onClick={() => void wiz.shell.open(settings.outputFolder)}>Open Folder</button></div>
              <div className="row" style={{ gap: 24 }}>{metric('Original', formatBytes(before))}{metric('Final', formatBytes(after))}{metric('Saved', `${percent(before, after)}%`)}</div>
              <span className="caption">{m.results.filter((r) => r.output).length} saved · {m.results.filter((r) => r.message.startsWith('Error:')).length} failed · {m.results.filter((r) => !r.output && !r.message.startsWith('Error:')).length} already compact</span>
              {firstSaved && (pdf ? <PdfPreviewFile input={firstSaved.input} output={firstSaved.output!} /> : <ImagePreview input={firstSaved.input} outputPath={firstSaved.output} />)}
              <hr className="divider" />
              {m.results.map((r) => (
                <div key={r.input} className="row">
                  <div className="col" style={{ gap: 4, flex: 1, minWidth: 0 }}><span className="ellipsis">{basename(r.input)}</span><span className="caption" style={{ color: r.message.startsWith('Error:') ? 'var(--red)' : undefined }}>{r.message}</span></div>
                  <span className="caption mono">{formatBytes(r.before)} → {formatBytes(r.after)}</span>
                  {r.output && <button className="btn" onClick={() => void wiz.shell.show(r.output!)}>Show</button>}
                </div>
              ))}
            </Card>
          )}
          <LockNote text="Originals stay untouched. Only smaller results are saved as new files." />
        </div>
      </div>
      <BottomBar>
        <span className="status">{m.status}</span>
        {m.busy && <button className="btn" onClick={() => store.set({ stop: true, status: 'Stopping after the current file…' })}>Cancel</button>}
        <button className="primary" disabled={m.busy || !m.files.length} onClick={() => void compressorStart(kind, settings.imageQuality)}><Icon name="arrow.down.right.and.arrow.up.left" />Compress {pdf ? 'PDFs' : 'Images'}</button>
      </BottomBar>
    </div>
  )
}

function PdfPreviewFile({ input, output }: { input: string; output: string }) {
  const [data, setData] = useState<Uint8Array | null>(null)
  useEffect(() => { void wiz.files.read(output).then(setData).catch(() => setData(null)) }, [output])
  return <PdfPreview input={input} output={data} />
}

export function Compressor() {
  const { compressorCategory, settings } = useStore(app)
  useEffect(() => { const s = compressors.Image.get(); if (!s.files.length && !s.busy) compressors.Image.set({ format: settings.defaultImageFormat }) }, [settings.defaultImageFormat])
  return (
    <div className="content" style={{ animation: 'none' }}>
      <div className="row" style={{ padding: '22px 36px 8px' }}>
        <span className="caption2" style={{ fontWeight: 600, letterSpacing: 1.5 }}>FILE COMPRESSOR</span>
        <span className="spacer" />
        <div style={{ width: 220, display: 'flex' }}><Segmented label="File category" value={compressorCategory} onChange={(v) => app.set({ compressorCategory: v })} options={[{ value: 'Image', label: 'Image' }, { value: 'PDF', label: 'PDF' }]} /></div>
      </div>
      <CompressorView key={compressorCategory} kind={compressorCategory} />
    </div>
  )
}
