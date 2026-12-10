// Media Downloader: a link becomes a file — Video MP4/MOV/MKV or Audio MP3/WAV (DownloaderView, WizLab 2.4.15).
import { useEffect } from 'react'
import type { DownloadEvent } from '@shared/types'
import { app, alertUser, createStore, updateSettings, useStore } from '../store'
import { basename, wiz } from '../api'
import { Disclosure, Heading, ProgressBar, Spinner, Select } from '../ui'
import { Icon } from '../icons'

export const mediaFormats = {
  video: ['MP4', 'MOV', 'MKV'],
  audio: ['MP3', 'WAV'],
  summary(format: string): string {
    switch (format) {
      case 'MOV': return 'For QuickTime and Final Cut'
      case 'MKV': return 'Highest quality, any codec'
      case 'MP3': return 'Small file · 192 kbps'
      case 'WAV': return 'Uncompressed, for editing'
      default: return 'Plays everywhere'
    }
  }
}

interface DownloadState {
  link: string; busy: boolean; progress: number; status: string; error: string | null; done: boolean; processing: boolean
  details: string; engineVersion: string; file: string | null; cancelled: boolean; updating: boolean
}
export const download = createStore<DownloadState>({
  link: '', busy: false, progress: 0, status: 'Ready when you are.', error: null, done: false, processing: false,
  details: '', engineVersion: '', file: null, cancelled: false, updating: false
})

let listening = false
function listen(): void {
  if (listening) return
  listening = true
  wiz.downloader.onEvent((e: DownloadEvent) => {
    const s = download.get()
    if (s.cancelled && e.kind !== 'exit') return
    switch (e.kind) {
      case 'progress': download.set({ processing: false, progress: e.value, status: e.message }); break
      case 'processing': download.set({ processing: true, status: e.message }); break
      case 'success': download.set({ done: true, progress: 1, status: e.message, file: e.file ?? null }); break
      case 'error': download.set({ error: e.message }); break
      case 'detail': download.set({ details: (s.details + e.message + '\n').slice(-6000) }); break
      case 'engine': download.set({ engineVersion: e.message }); break
      case 'exit': {
        const next: Partial<DownloadState> = { busy: false, processing: false }
        if (s.cancelled) { next.status = 'Download cancelled.'; next.done = false }
        else if (!e.ok || !s.done) { next.status = 'Download could not be completed.'; if (!s.error && !download.get().error) next.error = 'This link could not be downloaded. Check the link and internet connection, then try again.' }
        download.set(next)
        break
      }
    }
  })
}

export function Downloader() {
  const d = useStore(download)
  const { settings } = useStore(app)
  useEffect(listen, [])
  const format = settings.downloaderAudio ? settings.downloaderAudioFormat : settings.downloaderVideoFormat
  const start = async () => {
    if (d.busy) return
    download.set({ busy: true, done: false, cancelled: false, processing: true, progress: 0, error: null, details: '', file: null, status: 'Connecting to your link…' })
    try { await wiz.downloader.start(d.link, settings.downloaderFolder, format) } catch (error) {
      download.set({ busy: false, processing: false, error: error instanceof Error ? error.message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '') : String(error) })
    }
  }
  const cancel = () => { download.set({ cancelled: true, status: 'Cancelling…' }); void wiz.downloader.cancel() }
  const paste = async () => { const text = await navigator.clipboard.readText().catch(() => ''); if (text) download.set({ link: text.trim() }) }
  const chooseFolder = async () => { const folder = await wiz.dialog.folder(settings.downloaderFolder); if (folder) void updateSettings({ downloaderFolder: folder }) }
  const updateEngine = async () => {
    download.set({ updating: true })
    const result = await wiz.downloader.update()
    download.set({ updating: false })
    void alertUser('Download engine', result || 'yt-dlp is up to date.')
  }
  useEffect(() => { if (d.error) { const message = d.error; void alertUser('Unable to download', message).then(() => download.set({ error: null })) } }, [d.error])

  const card = (audio: boolean, title: string, icon: string, formats: string[], selection: string, set: (v: string) => void) => {
    const chosen = settings.downloaderAudio === audio
    const choose = () => void updateSettings({ downloaderAudio: audio })
    return (
      <div className={`format-card${chosen ? ' on' : ''}`}>
        <button className="pick" onClick={choose} aria-label={`${title}, ${selection}`}>
          <Icon name={icon} size={26} />
          <span className="col" style={{ gap: 5, minWidth: 0 }}>
            <strong style={{ fontSize: 14 }}>{title}</strong>
            <span className="caption ellipsis">{mediaFormats.summary(selection)}</span>
          </span>
        </button>
        <Select hideLabel label={`${title} format`} value={selection} options={formats.map((f) => ({ value: f, label: f }))}
          onChange={(v) => { set(v); choose() }} />
        <button className="radio" onClick={choose} aria-hidden="true" tabIndex={-1}><Icon name={chosen ? 'checkmark.circle.fill' : 'circle'} size={18} /></button>
      </div>
    )
  }

  return (
    <div className="scroll">
      <div className="page w880" style={{ padding: 40, gap: 28 }}>
        <Heading title="Media Downloader" subtitle="A link becomes a file. Ready for your next project." icon="arrow.down.circle" />
        <div className="platforms">
          <span><Icon name="play.rectangle.fill" size={14} />YouTube</span><span className="tertiary">·</span>
          <span><Icon name="music.note" size={14} />TikTok</span><span className="tertiary">·</span>
          <span><Icon name="person.2.fill" size={14} />Facebook Video &amp; Reels</span><span className="tertiary">·</span>
          <span><Icon name="pin.fill" size={14} />Pinterest</span>
        </div>
        <fieldset className="form-panel" disabled={d.busy} style={{ margin: 0 }}>
          <span className="headline row"><Icon name="link" />Add your link</span>
          <div className="row" style={{ gap: 12 }}>
            <input className="link-field" placeholder="Paste a YouTube, TikTok, Facebook or Pinterest link…" value={d.link} onChange={(e) => download.set({ link: e.target.value })}
              onKeyDown={(e) => { if (e.key === 'Enter' && d.link.trim()) void start() }} />
            <button className="btn large" onClick={() => void paste()}><Icon name="clipboard" />Paste</button>
          </div>
          <span className="caption">Pinterest: paste a video Pin URL or pin.it share link. Image-only Pins and boards are not supported.</span>
          <hr className="divider" />
          <span className="headline">Choose your format</span>
          <div className="format-cards">
            {card(false, 'Video', 'play.rectangle', mediaFormats.video, settings.downloaderVideoFormat, (v) => void updateSettings({ downloaderVideoFormat: v }))}
            {card(true, 'Audio', 'waveform', mediaFormats.audio, settings.downloaderAudioFormat, (v) => void updateSettings({ downloaderAudioFormat: v }))}
          </div>
          <hr className="divider" />
          <div className="row">
            <span style={{ width: 40, display: 'grid', placeItems: 'center', color: 'var(--accent)' }}><Icon name="folder" size={22} /></span>
            <div className="col" style={{ gap: 4, flex: 1, minWidth: 0 }}>
              <span className="caption">Save to</span>
              <strong style={{ fontWeight: 500 }}>{basename(settings.downloaderFolder)}</strong>
              <span className="caption ellipsis">{settings.downloaderFolder}</span>
            </div>
            <button className="btn" onClick={() => void chooseFolder()}>Change…</button>
          </div>
        </fieldset>
        <div className="col" style={{ gap: 14 }}>
          <div className="row" style={{ fontSize: 13 }}>
            <span className="row" style={{ gap: 6, color: d.done ? 'var(--green)' : 'var(--secondary)' }}><Icon name={d.done ? 'checkmark.circle.fill' : 'arrow.down.circle'} />{d.status}</span>
            <span className="spacer" />
            {d.busy && !d.processing && <span className="mono">{Math.round(d.progress * 100)}%</span>}
          </div>
          {d.busy && (d.processing ? <Spinner small /> : <ProgressBar value={d.progress} />)}
          <div className="row">
            {d.busy && <button className="btn" onClick={cancel}>Cancel</button>}
            {d.done && d.file && <button className="btn" onClick={() => void wiz.shell.show(d.file!)}><Icon name="folder" />Show File</button>}
            {d.done && <button className="btn" onClick={() => void wiz.shell.open(settings.downloaderFolder)}><Icon name="folder" />Open Folder</button>}
            <span className="spacer" />
            <button className="primary" style={{ padding: '9px 22px' }} disabled={d.busy || !d.link.trim()} onClick={() => void start()}>
              <Icon name="arrow.down.to.line" />{d.busy ? 'Downloading…' : `Download ${format}`}
            </button>
          </div>
        </div>
        <p className="lock-note"><Icon name="lock.shield" size={13} />Saved directly to your PC.</p>
        <div className="row caption2">
          {d.engineVersion && <span>{d.engineVersion}</span>}
          <span className="spacer" />
          <button className="btn link" disabled={d.busy || d.updating} onClick={() => void updateEngine()}>{d.updating ? 'Updating download engine…' : 'Update download engine'}</button>
        </div>
        {d.details && <Disclosure title="Download details"><pre className="error-text" style={{ color: 'var(--secondary)', fontFamily: 'Consolas, ui-monospace, monospace', margin: 0 }}>{d.details}</pre></Disclosure>}
      </div>
    </div>
  )
}
