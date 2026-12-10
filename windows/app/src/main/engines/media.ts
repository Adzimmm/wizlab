// Video to GIF with ffprobe/ffmpeg — the same rules as GIFEngine.swift (clip ≤ 30 s, 160–960 px, 5–24 FPS, loop or play once).
import { promises as fs } from 'node:fs'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
import type { GifArtifact, GifSettings, VideoInfo } from '../../shared/types'
import { killTree, lines, run, start } from './proc'

export interface MediaTools { ffmpeg: string; ffprobe: string }

export class MediaError extends Error {}

export async function probeVideo(tools: MediaTools, path: string): Promise<VideoInfo> {
  let json: { streams?: Record<string, any>[]; format?: Record<string, any> }
  try {
    const { stdout } = await run(tools.ffprobe, ['-v', 'error', '-print_format', 'json', '-show_format', '-show_streams', path], { timeout: 60000 })
    json = JSON.parse(stdout)
  } catch {
    throw new MediaError('This file has no readable video. Try an MP4 or MOV file.')
  }
  const video = (json.streams ?? []).find((s) => s.codec_type === 'video' && s.disposition?.attached_pic !== 1)
  const duration = Number(json.format?.duration ?? video?.duration)
  if (!video || !Number.isFinite(duration) || duration < 0.1) throw new MediaError('This file has no readable video. Try an MP4 or MOV file.')
  let width = Number(video.width), height = Number(video.height)
  if (!(width > 0 && height > 0)) throw new MediaError('The video dimensions could not be read.')
  const rotation = Number(video.side_data_list?.find((d: { rotation?: number }) => d.rotation !== undefined)?.rotation ?? video.tags?.rotate ?? 0)
  if (Math.abs(rotation) % 180 === 90) [width, height] = [height, width]
  return { path, duration, width, height }
}

export function validateGif(info: VideoInfo, s: GifSettings): void {
  const d = s.end - s.start
  if (!(Number.isFinite(s.start) && Number.isFinite(s.end) && s.start >= 0 && s.end <= info.duration + 0.001 && d >= 0.1 && d <= 30.001 && s.fps >= 5 && s.fps <= 24 && s.maxEdge >= 160 && s.maxEdge <= 960)) {
    throw new MediaError('Choose a clip between 0.1 and 30 seconds, up to 960 px and 24 FPS.')
  }
}

export function gifSize(info: VideoInfo, maxEdge: number): { width: number; height: number } {
  const edge = Math.min(maxEdge, Math.max(info.width, info.height))
  if (info.width >= info.height) return { width: edge, height: Math.max(1, Math.round((info.height * edge) / info.width)) }
  return { width: Math.max(1, Math.round((info.width * edge) / info.height)), height: edge }
}

export async function renderGif(tools: MediaTools, info: VideoInfo, settings: GifSettings, directory: string, progress: (value: number) => void, signal: AbortSignal): Promise<GifArtifact> {
  validateGif(info, settings)
  await fs.mkdir(directory, { recursive: true })
  const output = join(directory, `${randomUUID()}.gif`)
  const duration = settings.end - settings.start
  const size = gifSize(info, settings.maxEdge)
  const filter = `fps=${settings.fps},scale=${size.width}:${size.height}:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle`
  const args = ['-hide_banner', '-nostdin', '-y', '-ss', settings.start.toFixed(3), '-t', duration.toFixed(3), '-i', info.path, '-an', '-vf', filter, '-loop', settings.loop ? '0' : '-1', '-progress', 'pipe:1', '-nostats', output]
  let frames = 0
  const errors: string[] = []
  try {
    await new Promise<void>((resolve, reject) => {
      const child = start(tools.ffmpeg, args)
      const abort = () => { killTree(child); reject(new MediaError('Cancelled.')) }
      if (signal.aborted) return abort()
      signal.addEventListener('abort', abort, { once: true })
      lines(child.stdout, (line) => {
        const [key, value] = line.split('=')
        if (key === 'frame') frames = Number(value) || frames
        if (key === 'out_time_us' || key === 'out_time_ms') progress(Math.min(0.95, (Number(value) / 1e6 / duration) * 0.95))
      })
      lines(child.stderr, (line) => { errors.push(line); if (errors.length > 30) errors.shift() })
      child.on('error', (error) => reject(new MediaError(`ffmpeg could not start: ${error.message}`)))
      child.on('close', (code) => {
        signal.removeEventListener('abort', abort)
        if (signal.aborted) return
        if (code === 0) resolve()
        else reject(new MediaError(`Couldn't create the GIF. ${errors.slice(-3).join(' ')}`.trim()))
      })
    })
    const bytes = (await fs.stat(output)).size
    if (bytes <= 0) throw new MediaError('The GIF was empty. Try a different clip.')
    progress(1)
    return { path: output, bytes, width: size.width, height: size.height, frames: frames || Math.max(1, Math.round(duration * settings.fps)), settings }
  } catch (error) {
    await fs.rm(output, { force: true })
    throw error
  }
}
