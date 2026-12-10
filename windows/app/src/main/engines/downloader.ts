// Media Downloader: yt-dlp with the rules of downloader.py (WizLab 2.4.15).
// Video MP4/MOV/MKV, audio MP3/WAV. MOV and MKV get a final container step: copy the streams when they fit,
// otherwise convert to H.264/AAC (HEVC is tagged hvc1 so QuickTime-style players open it).
import { existsSync, promises as fs, statSync } from 'node:fs'
import { dirname, extname, join } from 'node:path'
import type { ChildProcess } from 'node:child_process'
import type { DownloadEvent } from '../../shared/types'
import { killTree, lines, run, start } from './proc'

export interface DownloadTools { ytdlp: string; ffmpeg: string; ffprobe: string }

export const VIDEO_FORMATS = ['MP4', 'MOV', 'MKV']
export const AUDIO_FORMATS = ['MP3', 'WAV']
const H264_AAC = 'bestvideo[ext=mp4][vcodec^=avc1]+bestaudio[ext=m4a]/best[ext=mp4]/best'
const HOSTS = ['youtube.com', 'youtu.be', 'tiktok.com', 'facebook.com', 'fb.watch', 'pinterest.com', 'pin.it']
const MOV_VIDEO = new Set(['h264', 'hevc', 'prores', 'mpeg4', 'mjpeg'])
const MOV_AUDIO = new Set(['aac', 'alac', 'mp3', 'ac3', 'eac3', 'pcm_s16le', 'pcm_s16be', 'pcm_s24le', 'pcm_s24be', 'pcm_f32le'])

export function hostOf(value: string): string {
  try { return new URL(value).hostname.toLowerCase() } catch { return '' }
}

/** Accepts TikTok's copied share text as well as a plain link. */
export function normalizeUrl(value: string): string {
  const match = value.trim().match(/https:\/\/[^\s<>"“”]+/)
  return match ? match[0].replace(/[.,);]+$/, '') : value.trim()
}

export function validUrl(value: string): boolean {
  let url: URL
  try { url = new URL(value) } catch { return false }
  const host = url.hostname.toLowerCase()
  return url.protocol === 'https:' && !url.username && HOSTS.some((h) => host === h || host.endsWith('.' + h))
}

export function isPinterest(value: string): boolean {
  const host = hostOf(value)
  return ['pinterest.com', 'pin.it'].some((h) => host === h || host.endsWith('.' + h))
}

export async function pinterestPin(value: string): Promise<string> {
  if (!isPinterest(value)) return value
  let url = value
  if (hostOf(url) === 'pin.it') {
    for (let hop = 0; hop < 10; hop++) {
      const response = await fetch(url, { redirect: 'manual', headers: { 'User-Agent': 'Mozilla/5.0' }, signal: AbortSignal.timeout(25000) })
      const location = response.headers.get('location')
      if (response.status < 300 || response.status >= 400 || !location) break
      const next = new URL(location, url).toString()
      if (!validUrl(next) || !isPinterest(next)) throw new Error('The Pinterest short link redirected outside Pinterest.')
      url = next
    }
  }
  const match = new URL(url).pathname.match(/^\/pin\/(?:[\w-]+--)?(\d+)\/?$/)
  if (!validUrl(url) || !isPinterest(url) || !match) throw new Error('Paste a link to one Pinterest video Pin, not a board or profile.')
  return `https://www.pinterest.com/pin/${match[1]}/`
}

export function friendlyError(message: string): string {
  const value = message.toLowerCase()
  const has = (...words: string[]) => words.some((w) => value.includes(w))
  if (has('login required', 'log in', 'requiring login', 'private video', 'friends only')) return 'This platform requires access to this video. Open the link in your browser and check that it is public.'
  if (has('403', '429', 'blocked', 'captcha', 'challenge')) return 'This platform blocked this request or limited downloads. Try again later or open the video in your browser.'
  if (has('no video formats', 'no video could', 'no formats found')) return 'This Pin or post has no downloadable video. Image-only Pins are not supported.'
  if (has('not available', 'unavailable', 'removed', 'not found')) return 'This video is unavailable, removed, or restricted in your region.'
  if (has('timed out', 'resolve', 'network', 'connection')) return 'The connection failed. Check your internet connection and try again.'
  return 'Download failed. See the details below for the exact reason.'
}

/** Format and post-processing options for one mode — the same choices as options() in downloader.py. */
export function formatArgs(mode: string, url: string, retry = false): string[] {
  const host = hostOf(url)
  const singleFile = host.endsWith('tiktok.com') || host === 'facebook.com' || host.endsWith('.facebook.com') || host === 'fb.watch' || isPinterest(url)
  const audio = AUDIO_FORMATS.includes(mode)
  const video = (selector: string) => (retry ? 'best/bestvideo+bestaudio' : singleFile && !audio ? 'best[ext=mp4]/best' : selector)
  switch (mode) {
    case 'MP3': return ['-f', retry ? 'best/bestvideo+bestaudio' : 'bestaudio/best', '-x', '--audio-format', 'mp3', '--audio-quality', '192K']
    case 'WAV': return ['-f', retry ? 'best/bestvideo+bestaudio' : 'bestaudio/best', '-x', '--audio-format', 'wav']
    case 'MOV': return ['-f', video(H264_AAC), '--merge-output-format', retry ? 'mkv' : 'mov']
    case 'MKV': return ['-f', video('bestvideo+bestaudio/best'), '--merge-output-format', 'mkv']
    default: return ['-f', video(H264_AAC), '--merge-output-format', 'mp4', '--recode-video', 'mp4']
  }
}

export function baseArgs(folder: string, ffmpegDir: string): string[] {
  return [
    '--ignore-config', '--no-playlist', '--no-overwrites', '--windows-filenames', '--no-color', '--newline', '--progress',
    '--socket-timeout', '25', '--retries', '3', '--fragment-retries', '3', '--extractor-retries', '2',
    '--ffmpeg-location', ffmpegDir, '-o', join(folder, '%(title).80s [%(id)s].%(ext)s'),
    '--progress-template', 'download:WIZPROG %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s',
    '--print', 'after_move:WIZFILE %(filepath)s'
  ]
}

async function codecs(tools: DownloadTools, file: string): Promise<{ video: Set<string>; audio: Set<string> } | null> {
  try {
    const { stdout } = await run(tools.ffprobe, ['-v', 'error', '-print_format', 'json', '-show_streams', file], { timeout: 60000 })
    const streams: { codec_type?: string; codec_name?: string }[] = JSON.parse(stdout).streams ?? []
    const pick = (kind: string) => new Set(streams.filter((s) => s.codec_type === kind).map((s) => String(s.codec_name)))
    return { video: pick('video'), audio: pick('audio') }
  } catch {
    return null
  }
}

export class Download {
  private child: ChildProcess | null = null
  private cancelled = false
  constructor(private readonly tools: DownloadTools, private readonly emit: (event: DownloadEvent) => void) {}

  cancel(): void {
    this.cancelled = true
    if (this.child) killTree(this.child)
  }

  async start(text: string, folder: string, mode: string): Promise<void> {
    let ok = false
    try {
      ok = await this.run(text, folder, mode)
    } catch (error) {
      if (!this.cancelled) {
        const message = error instanceof Error ? error.message : String(error)
        this.emit({ kind: 'error', message })
      }
    } finally {
      this.child = null
      this.emit({ kind: 'exit', ok: ok && !this.cancelled, cancelled: this.cancelled })
    }
  }

  private async run(text: string, folder: string, mode: string): Promise<boolean> {
    mode = mode.toUpperCase()
    if (!VIDEO_FORMATS.includes(mode) && !AUDIO_FORMATS.includes(mode)) throw new Error('Choose MP4, MOV or MKV for video, or MP3 or WAV for audio.')
    let url = normalizeUrl(text)
    if (!validUrl(url)) throw new Error('Paste a valid HTTPS YouTube, TikTok, Facebook or Pinterest video link.')
    if (!existsSync(folder) || !statSync(folder).isDirectory()) throw new Error('Choose an existing download folder.')
    if (![this.tools.ytdlp, this.tools.ffmpeg, this.tools.ffprobe].every((p) => existsSync(p))) throw new Error('The download engine is missing. Reinstall WizLab to restore it.')
    if (isPinterest(url)) {
      this.emit({ kind: 'processing', message: 'Opening your Pinterest Pin…' })
      url = await pinterestPin(url)
    }
    try {
      const { stdout } = await run(this.tools.ytdlp, ['--version'], { timeout: 60000 })
      this.emit({ kind: 'engine', message: 'yt-dlp ' + stdout.trim() })
    } catch { /* the download below reports a missing engine */ }
    let result = await this.ytdlp(url, folder, mode, false)
    if (!result.ok && !this.cancelled && /requested format/i.test(result.error)) {
      this.emit({ kind: 'processing', message: 'Trying another available media format…' })
      result = await this.ytdlp(url, folder, mode, true)
    }
    if (this.cancelled) return false
    if (!result.ok || result.files.length === 0) {
      const reason = result.error || 'The download could not be completed.'
      this.emit({ kind: 'error', message: friendlyError(reason) + '\n\n' + reason })
      return false
    }
    let final = result.files[result.files.length - 1]
    if (mode === 'MOV' || mode === 'MKV') final = await this.container(final, mode.toLowerCase() as 'mov' | 'mkv')
    if (this.cancelled) return false
    this.emit({ kind: 'success', message: 'Done. Your file is ready.', file: final })
    return true
  }

  private ytdlp(url: string, folder: string, mode: string, retry: boolean): Promise<{ ok: boolean; files: string[]; error: string }> {
    return new Promise((resolve) => {
      const args = [...baseArgs(folder, dirname(this.tools.ffmpeg)), ...formatArgs(mode, url, retry), '--', url]
      const child = start(this.tools.ytdlp, args, { ...process.env, PYTHONIOENCODING: 'utf-8', PYTHONUTF8: '1' })
      this.child = child
      const files: string[] = []
      let lastError = ''
      let preparing = false
      lines(child.stdout, (line) => {
        if (line.startsWith('WIZFILE ')) { files.push(line.slice(8).trim()); return }
        if (line.startsWith('WIZPROG ')) {
          const [done, total, estimate] = line.slice(8).trim().split(/\s+/).map((v) => Number(v))
          const size = Number.isFinite(total) && total > 0 ? total : Number.isFinite(estimate) && estimate > 0 ? estimate : 0
          const value = size > 0 && Number.isFinite(done) ? Math.min(1, done / size) : 0
          if (value >= 1) {
            if (!preparing) this.emit({ kind: 'processing', message: 'Preparing your file…' })
            preparing = true
          } else {
            preparing = false
            this.emit({ kind: 'progress', value, message: 'Downloading media…' })
          }
        }
      })
      lines(child.stderr, (line) => {
        const text = line.trim()
        if (/^(ERROR|WARNING):/.test(text)) this.emit({ kind: 'detail', message: text })
        if (text.startsWith('ERROR:')) lastError = text.replace(/^ERROR:\s*/, '')
      })
      child.on('error', (error) => resolve({ ok: false, files, error: `The download engine could not start: ${error.message}` }))
      child.on('close', (code) => resolve({ ok: code === 0, files, error: lastError }))
    })
  }

  async container(file: string, target: 'mov' | 'mkv'): Promise<string> {
    const source = extname(file).slice(1).toLowerCase()
    if (source === target) return file
    const output = file.slice(0, file.length - extname(file).length) + '.' + target
    if (existsSync(output)) { await fs.rm(file, { force: true }); return output } // never overwrite a saved file
    const found = await codecs(this.tools, file)
    const fits = target === 'mkv' || (found !== null && [...found.video].every((c) => MOV_VIDEO.has(c)) && [...found.audio].every((c) => MOV_AUDIO.has(c)))
    let copied = false
    if (fits) {
      this.emit({ kind: 'processing', message: `Saving as ${target.toUpperCase()}…` })
      const extra = target === 'mov' ? ['-c:s', 'mov_text', ...(found?.video.has('hevc') ? ['-tag:v', 'hvc1'] : [])] : []
      copied = await this.ffmpeg(['-i', file, '-map', '0', '-dn', '-ignore_unknown', '-c', 'copy', ...extra, output])
      if (!copied) await fs.rm(output, { force: true })
    }
    if (!copied && !this.cancelled) {
      this.emit({ kind: 'processing', message: `Converting to ${target.toUpperCase()}…` })
      const converted = await this.ffmpeg(['-i', file, '-map', '0:v:0', '-map', '0:a:0?', '-dn', '-sn', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '18', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-b:a', '192k', output])
      if (!converted) {
        await fs.rm(output, { force: true })
        if (this.cancelled) return file
        throw new Error(`The video was downloaded but could not be saved as ${target.toUpperCase()}. The original download was kept: ${file}`)
      }
    }
    if (this.cancelled) { await fs.rm(output, { force: true }); return file }
    await fs.rm(file, { force: true })
    return output
  }

  private ffmpeg(args: string[]): Promise<boolean> {
    return new Promise((resolve) => {
      const child = start(this.tools.ffmpeg, ['-hide_banner', '-nostdin', '-y', ...args])
      this.child = child
      child.stdout?.resume()
      lines(child.stderr, () => undefined)
      child.on('error', () => resolve(false))
      child.on('close', (code) => resolve(code === 0 && !this.cancelled))
    })
  }
}
