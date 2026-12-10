// Child processes that can be cancelled together with their children (yt-dlp starts ffmpeg).
import { spawn, execFile, type ChildProcess } from 'node:child_process'

export function run(command: string, args: string[], options: { timeout?: number } = {}): Promise<{ stdout: string; stderr: string }> {
  return new Promise((resolve, reject) => {
    execFile(command, args, { windowsHide: true, maxBuffer: 64 * 1024 * 1024, timeout: options.timeout ?? 0 }, (error, stdout, stderr) => {
      if (error) reject(Object.assign(error, { stdout: String(stdout), stderr: String(stderr) }))
      else resolve({ stdout: String(stdout), stderr: String(stderr) })
    })
  })
}

export function start(command: string, args: string[], env?: NodeJS.ProcessEnv): ChildProcess {
  return spawn(command, args, { windowsHide: true, detached: process.platform !== 'win32', stdio: ['ignore', 'pipe', 'pipe'], env: env ?? process.env })
}

/** Stops a process and everything it started. */
export function killTree(child: ChildProcess): void {
  if (child.exitCode !== null || child.pid === undefined) return
  if (process.platform === 'win32') {
    spawn('taskkill', ['/pid', String(child.pid), '/T', '/F'], { windowsHide: true, stdio: 'ignore' })
  } else {
    try { process.kill(-child.pid, 'SIGTERM') } catch { child.kill('SIGTERM') }
  }
}

/** Calls onLine for every complete line of a stream. */
export function lines(stream: NodeJS.ReadableStream | null, onLine: (line: string) => void): void {
  if (!stream) return
  let buffer = ''
  stream.setEncoding?.('utf8')
  stream.on('data', (chunk: string) => {
    buffer += chunk
    let index: number
    while ((index = buffer.search(/\r?\n|\r/)) >= 0) {
      const line = buffer.slice(0, index)
      buffer = buffer.slice(index + (buffer[index] === '\r' && buffer[index + 1] === '\n' ? 2 : 1))
      if (line.trim()) onLine(line)
    }
  })
  stream.on('end', () => { if (buffer.trim()) onLine(buffer) })
}
