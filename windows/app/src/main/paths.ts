// Where the bundled engines live: resources\bin in the installed app; vendor\… or the system tools while developing on a Mac.
import { app } from 'electron'
import { existsSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const windows = process.platform === 'win32'

export function binDir(): string {
  if (process.env.WIZLAB_BIN) return process.env.WIZLAB_BIN
  if (app.isPackaged) return join(process.resourcesPath, 'bin')
  return join(app.getAppPath(), '..', 'vendor', windows ? 'win-x64' : 'darwin')
}

function pick(name: string, fallbacks: string[]): string {
  const bundled = join(binDir(), windows ? `${name}.exe` : name)
  if (existsSync(bundled)) return bundled
  return fallbacks.find((f) => existsSync(f)) ?? bundled
}

export const tools = {
  ffmpeg: () => pick('ffmpeg', ['/opt/homebrew/bin/ffmpeg', '/usr/local/bin/ffmpeg']),
  ffprobe: () => pick('ffprobe', ['/opt/homebrew/bin/ffprobe', '/usr/local/bin/ffprobe']),
  ytdlp: () => pick('yt-dlp', [join(homedir(), '.adzim_downloader', 'venv', 'bin', 'yt-dlp'), '/opt/homebrew/bin/yt-dlp'])
}
