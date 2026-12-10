// Image Converter: SVG, RAW and photos to popular formats (RawConverterView).
import { useState } from 'react'
import type { ImageResult } from '@shared/types'
import { addHistory, app, chooseOutputFolder, createStore, useStore } from '../store'
import { basename, extOf, formatBytes, wiz } from '../api'
import { BeforeAfter, BottomBar, Card, Disclosure, DropArea, Heading, LockNote, ProgressBar, Range, Select, StatusBadge, useImagePreview } from '../ui'
import { Icon } from '../icons'

export const converterFormats = ['PNG', 'JPEG', 'AVIF', 'TIFF', 'BMP', 'GIF', 'JPEG 2000', 'WebP', 'ICNS'] as const
type Format = (typeof converterFormats)[number]
const lossy: Format[] = ['JPEG', 'AVIF', 'JPEG 2000', 'WebP']

interface ConverterState {
  files: string[]; format: Format; quality: number; edge: number; status: string; busy: boolean; progress: number
  completed: string[]; report: string[][]; error: string | null; previewSource: string | null; previewOutput: string | null; stop: boolean
}
export const converter = createStore<ConverterState>({
  files: [], format: 'PNG', quality: 0.9, edge: 0, status: 'Choose images to get started.', busy: false, progress: 0,
  completed: [], report: [], error: null, previewSource: null, previewOutput: null, stop: false
})

export function converterAdd(paths: string[], replace = false): void {
  const s = converter.get()
  if (s.busy) return
  const files = replace ? [] : [...s.files]
  for (const p of paths) if (!files.includes(p)) files.push(p)
  converter.set({ files, completed: [], error: null, status: `${files.length} images ready.` })
}

export async function converterRun(): Promise<void> {
  const s = converter.get()
  if (s.busy || !s.files.length) return
  const { format, quality, edge } = s
  converter.set({ busy: true, completed: [], previewSource: null, previewOutput: null, report: [], error: null, progress: 0, stop: false })
  const successes: string[] = [], failures: string[] = []
  for (const [index, path] of s.files.entries()) {
    if (converter.get().stop) break
    const result: ImageResult = await wiz.images.convert(path, format, quality, edge)
    if (result.output) {
      successes.push(result.output)
      if (!converter.get().previewSource) converter.set({ previewSource: path, previewOutput: result.output })
      converter.set((c) => ({ report: [...c.report, [path, result.output!, 'Saved', String(result.before), String(result.after)]] }))
      await addHistory({ tool: 'Image Converter', input: path, output: result.output, result: `Converted to ${format}`, before: result.before, after: result.after, settings: { format, quality: String(quality), edge: String(edge) } })
    } else {
      failures.push(`${basename(path)}: ${result.message}`)
      converter.set((c) => ({ report: [...c.report, [path, '', result.message, String(result.before), '0']] }))
      await addHistory({ tool: 'Image Converter', input: path, output: null, result: result.message, before: result.before, after: 0 })
    }
    converter.set({ completed: [...successes], progress: (index + 1) / s.files.length, status: `Processed ${index + 1} of ${s.files.length}…` })
  }
  const stopped = converter.get().stop
  converter.set({ busy: false, status: `${stopped ? 'Stopped' : 'Done'}. ${successes.length} ${format} files saved. ${failures.length} failed.`, error: failures.length ? failures.slice(0, 10).join('\n') : null })
}

function Preview({ before, after }: { before: string; after: string }) {
  const a = useImagePreview(before, 900), b = useImagePreview(after, 900)
  return <Card className="pad col"><span className="headline">Before / After</span><BeforeAfter before={a.url} after={b.url} /></Card>
}

export function Converter() {
  const c = useStore(converter)
  const { settings } = useStore(app)
  const [first] = useState(() => { if (!converter.get().files.length && !converter.get().busy) converter.set({ format: settings.defaultImageFormat }); return true })
  void first
  const choose = async () => { const paths = await wiz.dialog.open('images', true); if (paths.length) converterAdd(paths) }
  const exportReport = () => void wiz.history.export('WizLab Conversion Report', [['Input', 'Output', 'Status', 'Before bytes', 'After bytes'], ...c.report,
    ['TOTAL', '', `${c.report.filter((r) => r[2] === 'Saved').length} saved; ${c.report.filter((r) => r[2] !== 'Saved').length} failed`, String(c.report.reduce((n, r) => n + Number(r[3]), 0)), String(c.report.reduce((n, r) => n + Number(r[4]), 0))]])
  return (
    <div className="content" style={{ animation: 'none' }}>
      <div className="scroll">
        <div className="page w940">
          <Heading title="Image Converter" subtitle="One place for your images. Choose a format and make it yours." icon="arrow.triangle.2.circlepath" />
          <div className="row"><StatusBadge text={c.busy ? 'Processing' : c.completed.length ? 'Completed' : 'Ready'} busy={c.busy} done={c.completed.length > 0} /><span className="spacer" /><span className="lock-note"><Icon name="lock.shield" size={13} />Processed locally</span></div>
          <Card className="col" style={{ padding: 26, gap: 20 }}>
            <fieldset className="col" style={{ gap: 20, border: 0, padding: 0, margin: 0 }} disabled={c.busy}>
              <DropArea title="Drop images here" detail="SVG · RAW · PNG · JPEG · HEIC · WebP · more" symbol="photo.stack" onChoose={() => void choose()} onAdd={(p) => converterAdd(p)} disabled={c.busy} />
              {c.files.length > 0 && <>
                <div className="row"><span className="headline">{c.files.length} images selected</span><span className="spacer" /><button className="btn" onClick={() => converter.set({ files: [], completed: [], status: 'Choose images to get started.' })}>Clear</button></div>
                <span className="file-list">{c.files.map(basename).join(' · ')}</span>
              </>}
              <hr className="divider" />
              <Select label="Convert to" value={c.format} options={converterFormats.map((f) => ({ value: f, label: f }))} onChange={(v) => converter.set({ format: v })} />
              <div className="row"><span>Quality</span><Range label="Quality" value={c.quality} min={0.1} max={1} step={0.05} disabled={!lossy.includes(c.format)} onChange={(v) => converter.set({ quality: v })} /><span className="mono" style={{ width: 45, textAlign: 'right' }}>{Math.round(c.quality * 100)}%</span></div>
              <Select label="Longest edge" value={c.edge} options={[{ value: 0, label: 'Original size' }, ...[3840, 2560, 1920, 1280].map((v) => ({ value: v, label: `${v} px` }))]} onChange={(v) => converter.set({ edge: v })} />
              <span className="caption">PNG, TIFF, WebP, AVIF and ICNS preserve transparency. JPEG and BMP use a white background. ICNS makes a full Mac icon (16 to 1024 px) on a transparent square. Image metadata is removed.</span>
              <hr className="divider" />
              <div className="row"><div className="col" style={{ gap: 4, flex: 1, minWidth: 0 }}><span className="caption">Save to</span><span className="ellipsis">{settings.outputFolder}</span></div><button className="btn" onClick={() => void chooseOutputFolder()}>Change…</button></div>
              <Disclosure title="Supported input formats on this PC"><span className="caption">AVIF · BMP · CR2 · CR3 · DNG · GIF · HEIC · HEIF · ICNS (Mac icons) · ICO · JPEG · JPEG 2000 · NEF · ARW · ORF · PEF · PNG · PSD · RAF · RW2 · SRW · SVG · TGA · TIFF · WebP · X3F and other camera RAW files</span></Disclosure>
              <span className="caption">Still images up to 100 MP. Animated or multi-page files are skipped to avoid losing frames. HEIC and RAW files are read on this PC without extra software.</span>
            </fieldset>
          </Card>
          {c.busy && <ProgressBar value={c.progress} />}
          {c.error && <Card className="pad-sm error-text">{c.error}</Card>}
          {c.previewSource && c.previewOutput && <Preview before={c.previewSource} after={c.previewOutput} />}
          {c.completed.length > 0 && (
            <div className="row">
              <button className="btn" onClick={() => void wiz.shell.show(c.completed[0])}><Icon name="folder" />Show converted files</button>
              <button className="btn" onClick={exportReport}>Export Report</button>
              <span className="caption">{c.completed.length} files · {formatBytes(c.report.reduce((n, r) => n + Number(r[4]), 0))} · {extOf(c.completed[0]).toUpperCase()}</span>
            </div>
          )}
          <LockNote text="Processed on your PC. Originals are never overwritten." />
        </div>
      </div>
      <BottomBar>
        <span className="status">{c.status}</span>
        {c.busy && <button className="btn" onClick={() => converter.set({ stop: true })}>Cancel</button>}
        <button className="primary" disabled={c.busy || !c.files.length} onClick={() => void converterRun()}>Convert Images<Icon name="arrow.right" /></button>
      </BottomBar>
    </div>
  )
}
