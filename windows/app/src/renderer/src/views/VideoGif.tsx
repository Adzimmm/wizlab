// Video to GIF: trim, preview, then save (VideoGIF.swift).
import { useEffect, useRef, useState } from 'react'
import type { GifArtifact, GifSettings, VideoInfo } from '@shared/types'
import { addHistory, app, chooseOutputFolder, createStore, useStore } from '../store'
import { basename, formatBytes, mediaUrl, stemOf, wiz } from '../api'
import { BottomBar, Card, DropArea, Heading, LockNote, ProgressBar, Range, Segmented, Select, Spinner, Toggle, WorkflowSteps } from '../ui'
import { Icon } from '../icons'

interface GifState {
  info: VideoInfo | null; settings: GifSettings; artifact: GifArtifact | null; saved: string | null
  busy: boolean; loading: boolean; progress: number; error: string | null; status: string; showGif: boolean
}
const defaults: GifSettings = { start: 0, end: 5, maxEdge: 480, fps: 15, loop: true }
export const gif = createStore<GifState>({
  info: null, settings: defaults, artifact: null, saved: null, busy: false, loading: false, progress: 0, error: null,
  status: 'Choose a video to get started.', showGif: false
})

const clean = (e: unknown) => (e instanceof Error ? e.message : String(e)).replace(/^Error invoking remote method '[^']+': (\w*Error: )?/, '')

function invalidate(): void {
  const { artifact } = gif.get()
  if (artifact) void wiz.gif.discard(artifact.path)
  gif.set({ artifact: null, saved: null, showGif: false, error: null, status: "Settings changed. Generate a preview when you're ready." })
}

function setSettings(next: GifSettings): void {
  const current = gif.get().settings
  if (JSON.stringify(current) === JSON.stringify(next)) return
  gif.set({ settings: next })
  invalidate()
}

export async function gifLoad(path: string, restoring?: Record<string, string>): Promise<void> {
  if (gif.get().busy) return
  invalidate()
  gif.set({ info: null, error: null, loading: true, status: 'Reading your video…' })
  try {
    const info = await wiz.gif.probe(path)
    const next: GifSettings = { ...defaults, end: Math.min(5, info.duration) }
    if (restoring) {
      next.start = Math.max(0, Math.min(Number(restoring.start) || 0, info.duration - 0.1))
      next.end = Math.min(info.duration, Math.min(next.start + 30, Math.max(next.start + 0.1, Number(restoring.end) || next.start + 5)))
      next.maxEdge = Math.min(960, Math.max(160, Number(restoring.edge) || 480))
      next.fps = Math.min(24, Math.max(5, Number(restoring.fps) || 15))
      next.loop = restoring.loop !== 'false'
    }
    gif.set({ info, settings: next, loading: false, status: 'Set your clip, then generate a preview.' })
  } catch (error) {
    gif.set({ loading: false, error: "Couldn't open this video. Try an MP4 or MOV file.\n" + clean(error), status: 'Choose another video to continue.' })
  }
}

const presets: Record<string, { maxEdge: number; fps: number }> = { Small: { maxEdge: 320, fps: 10 }, Balanced: { maxEdge: 480, fps: 15 }, Smooth: { maxEdge: 720, fps: 24 } }
const presetName = (s: GifSettings) => Object.entries(presets).find(([, p]) => p.maxEdge === s.maxEdge && p.fps === s.fps)?.[0] ?? 'Custom'

export function VideoGif() {
  const g = useStore(gif)
  const { settings: prefs } = useStore(app)
  const video = useRef<HTMLVideoElement>(null)
  const still = useRef<HTMLCanvasElement>(null)
  const image = useRef<HTMLImageElement>(null)
  const [animate, setAnimate] = useState(!window.matchMedia('(prefers-reduced-motion: reduce)').matches)
  const [videoFailed, setVideoFailed] = useState(false)
  useEffect(() => wiz.gif.onProgress((value) => gif.set({ progress: value })), [])
  useEffect(() => setVideoFailed(false), [g.info?.path])
  useEffect(() => () => video.current?.pause(), [])
  const s = g.settings
  const info = g.info
  const choose = async () => { if (g.busy) return; const [path] = await wiz.dialog.open('video', false); if (path) void gifLoad(path) }
  const setStart = (value: number) => {
    if (!info || !Number.isFinite(value)) return
    const start = Math.max(0, Math.min(value, info.duration - 0.1))
    setSettings({ ...s, start, end: Math.min(info.duration, Math.min(start + 30, Math.max(start + 0.1, s.end))) })
    if (video.current) { video.current.pause(); video.current.currentTime = start }
  }
  const setEnd = (value: number) => {
    if (!info || !Number.isFinite(value)) return
    setSettings({ ...s, end: Math.min(info.duration, Math.min(s.start + 30, Math.max(s.start + 0.1, value))) })
  }
  const playClip = () => {
    const v = video.current
    if (!v) return
    v.currentTime = s.start
    const stop = () => { if (v.currentTime >= gif.get().settings.end) { v.pause(); v.removeEventListener('timeupdate', stop) } }
    v.addEventListener('timeupdate', stop)
    void v.play()
  }
  const generate = async () => {
    if (!info || g.busy || g.loading) return
    invalidate()
    video.current?.pause()
    gif.set({ busy: true, progress: 0, status: 'Creating your GIF…' })
    try {
      const artifact = await wiz.gif.render(info, s)
      gif.set({ artifact, showGif: true, status: 'Preview ready. Save it when you’re happy.' })
    } catch (error) {
      const message = clean(error)
      if (message.includes('Cancelled')) gif.set({ status: 'Cancelled. Your video is ready to try again.' })
      else gif.set({ error: message, status: 'Couldn’t create the GIF.' })
    }
    gif.set({ busy: false })
  }
  const save = async () => {
    if (!g.artifact || !info || g.busy) return
    gif.set({ busy: true, status: 'Saving your GIF…' })
    try {
      const output = await wiz.gif.save(g.artifact.path, stemOf(info.path))
      gif.set({ saved: output, status: 'Saved. Your GIF is ready to share.' })
      const [source] = await wiz.files.info([info.path])
      const a = g.artifact.settings
      await addHistory({ tool: 'Video to GIF', input: info.path, output, result: 'Saved GIF', before: source?.size ?? 0, after: g.artifact.bytes,
        settings: { start: String(a.start), end: String(a.end), edge: String(a.maxEdge), fps: String(a.fps), loop: String(a.loop) } })
    } catch (error) { gif.set({ error: clean(error), status: 'Couldn’t save. Choose another output folder.' }) }
    gif.set({ busy: false })
  }
  // Pausing the GIF shows the current frame as a still picture.
  useEffect(() => {
    if (animate || !image.current || !still.current) return
    const img = image.current, canvas = still.current
    canvas.width = img.naturalWidth; canvas.height = img.naturalHeight
    canvas.getContext('2d')?.drawImage(img, 0, 0)
  }, [animate, g.artifact])

  const fixed = (n: number) => n.toFixed(1)
  const timeField = (title: string, value: number, set: (v: number) => void) => (
    <label className="time-field"><span style={{ flex: 1 }}>{title}</span>
      <input className="field" type="number" step={0.1} value={fixed(value)} onChange={(e) => set(Number(e.target.value))} aria-label={`Clip ${title.toLowerCase()}`} />sec
    </label>
  )
  return (
    <div className="content" style={{ animation: 'none' }}>
      <div className="scroll">
        <div className="page w1200" style={{ padding: 30 }}>
          <Heading title="Video to GIF" subtitle="Turn a moment into a loop. Trim, preview, then save." icon="film.stack" />
          <WorkflowSteps current={!info ? 0 : !g.artifact ? 1 : 2} labels={['Choose video', 'Trim & customise', 'Preview & save']} />
          {!info ? (
            <div className="col" style={{ gap: 24 }}>
              <DropArea title="Drop a video to make your first GIF" detail="MP4, MOV, M4V, MKV, WebM and other common videos." symbol="film.stack" button="Choose video" disabled={g.loading} onChoose={() => void choose()} onAdd={(paths) => void gifLoad(paths[0])} />
              {g.loading && <div className="row muted" style={{ justifyContent: 'center' }}><Spinner />Reading your video…</div>}
              <div className="row" style={{ gap: 18, alignItems: 'stretch' }}>
                {[['scissors', 'Keep the best part', 'Choose any clip up to 30 seconds.'], ['slider.horizontal.3', 'Find the right size', 'Balance detail, smoothness and file size.'], ['play.rectangle', 'See it before saving', 'Preview the GIF and its exact size.']].map(([icon, title, detail]) => (
                  <Card key={title} className="feature"><Icon name={icon} size={20} /><strong>{title}</strong><span className="caption">{detail}</span></Card>
                ))}
              </div>
            </div>
          ) : (
            <div className="gif-layout">
              <Card className="gif-preview">
                <div className="row">
                  <div className="col" style={{ gap: 4, flex: 1, minWidth: 0 }}>
                    <span className="headline ellipsis">{basename(info.path)}</span>
                    <span className="caption mono">{info.width} × {info.height} · {fixed(info.duration)}s</span>
                  </div>
                  <button className="btn" disabled={g.busy} onClick={() => void choose()} data-tip="Choose another video">Change</button>
                </div>
                <Segmented label="Preview" value={g.showGif} onChange={(v) => { gif.set({ showGif: v }); if (v) video.current?.pause() }}
                  options={[{ value: false, label: 'Original video' }, { value: true, label: 'GIF preview', disabled: !g.artifact }]} />
                <div className="gif-stage">
                  {g.showGif && g.artifact ? (
                    <>
                      <img ref={image} src={mediaUrl(g.artifact.path)} alt="Animated GIF preview" style={{ display: animate ? 'block' : 'none' }} />
                      {!animate && <canvas ref={still} aria-label="Paused GIF frame" />}
                    </>
                  ) : videoFailed ? (
                    <em>This video can’t be previewed here, but WizLab can still make a GIF from it.</em>
                  ) : (
                    <video ref={video} key={info.path} src={mediaUrl(info.path)} muted controls preload="metadata" onError={() => setVideoFailed(true)}
                      onLoadedMetadata={(e) => { e.currentTarget.currentTime = s.start }} />
                  )}
                </div>
                <div className="row caption mono">
                  {g.showGif && g.artifact ? (
                    <>
                      <span className="row" style={{ gap: 5 }}><Icon name="doc.text" size={13} />{formatBytes(g.artifact.bytes)}</span>
                      <span className="muted">{g.artifact.width} × {g.artifact.height} · {g.artifact.frames} frames</span>
                      <span className="spacer" />
                      <button className="btn plain" onClick={() => setAnimate(!animate)}>{animate ? 'Pause' : 'Play'}</button>
                    </>
                  ) : (
                    <>
                      <span className="muted">Clip: {fixed(s.start)}s – {fixed(s.end)}s</span>
                      <span className="spacer" />
                      <button className="btn plain" disabled={g.busy || videoFailed} onClick={playClip}><Icon name="play.fill" size={12} />Play selection</button>
                    </>
                  )}
                </div>
              </Card>
              <Card className="gif-inspector">
                <fieldset className="col" style={{ gap: 16, border: 0, padding: 0, margin: 0 }} disabled={g.busy || g.loading}>
                  <span className="headline row"><Icon name="slider.horizontal.3" />Clip settings</span>
                  <div className="row"><strong style={{ fontSize: 13 }}>Trim</strong><span className="spacer" /><span className="caption mono" style={{ color: 'var(--accent)' }}>{fixed(s.end - s.start)} seconds</span></div>
                  {timeField('Start', s.start, setStart)}
                  <Range label="Clip start" value={s.start} min={0} max={Math.max(0.001, info.duration - 0.1)} step={0.1} disabled={info.duration <= 0.11} onChange={setStart} />
                  {timeField('End', s.end, setEnd)}
                  <Range label="Clip end" value={s.end} min={s.start + 0.1} max={Math.max(s.start + 0.101, Math.min(info.duration, s.start + 30))} step={0.1} disabled={info.duration <= 0.11} onChange={setEnd} />
                  <span className="caption">Up to 30 seconds per GIF. Shorter clips make smaller files.</span>
                  <hr className="divider" />
                  <strong style={{ fontSize: 13 }}>Quality preset</strong>
                  <Segmented label="Quality preset" value={presetName(s)} onChange={(name) => { const p = presets[name]; if (p) setSettings({ ...s, ...p }) }}
                    options={[...Object.keys(presets).map((k) => ({ value: k, label: k })), ...(presetName(s) === 'Custom' ? [{ value: 'Custom', label: 'Custom' }] : [])]} />
                  <Select label="Longest edge" value={s.maxEdge} options={[320, 480, 640, 720, 960].map((v) => ({ value: v, label: `${v} px` }))} onChange={(v) => setSettings({ ...s, maxEdge: v })} />
                  <Select label="Frame rate" value={s.fps} options={[5, 10, 15, 20, 24].map((v) => ({ value: v, label: `${v} FPS` }))} onChange={(v) => setSettings({ ...s, fps: v })} />
                  <span className="caption">Aspect ratio is preserved. Small videos keep their original resolution.</span>
                  <Toggle label="Loop forever" checked={s.loop} onChange={(v) => setSettings({ ...s, loop: v })} />
                </fieldset>
                <hr className="divider" />
                <div className="col" style={{ gap: 10 }}>
                  <strong className="row" style={{ fontSize: 13 }}><Icon name="folder" size={14} />Save to</strong>
                  <span className="caption" style={{ wordBreak: 'break-all' }}>{prefs.outputFolder}</span>
                  <button className="btn" style={{ alignSelf: 'flex-start' }} disabled={g.busy} onClick={() => void chooseOutputFolder()}>Change folder…</button>
                </div>
              </Card>
            </div>
          )}
          {g.error && <Card className="pad-sm row error-text" style={{ alignItems: 'flex-start' }}><Icon name="exclamationmark.circle" />{g.error}</Card>}
          <LockNote text="Processed on your PC · GIFs have no audio" />
        </div>
      </div>
      {info && (
        <BottomBar>
          <span style={{ color: g.saved ? 'var(--green)' : 'var(--accent)', display: 'grid' }}><Icon name={g.saved ? 'checkmark.circle.fill' : g.artifact ? 'checkmark.circle' : 'info.circle'} /></span>
          <div className="col" style={{ gap: 7, flex: 1 }}>
            <span>{g.status}</span>
            {g.busy && !g.artifact && <div style={{ maxWidth: 280 }}><ProgressBar value={g.progress} /></div>}
          </div>
          {g.busy && !g.artifact && <button className="btn" onClick={() => { gif.set({ status: 'Cancelling…' }); void wiz.gif.cancel() }}>Cancel</button>}
          {g.saved ? <button className="primary" onClick={() => void wiz.shell.show(g.saved!)}><Icon name="folder" />Show GIF in folder</button>
            : g.artifact ? <button className="primary" disabled={g.busy} onClick={() => void save()}><Icon name="square.and.arrow.down" />Save GIF</button>
              : <button className="primary" disabled={g.busy} onClick={() => void generate()}><Icon name="sparkles" />{g.busy ? 'Creating GIF…' : 'Generate GIF preview'}</button>}
        </BottomBar>
      )}
    </div>
  )
}
