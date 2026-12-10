// IPC handlers: the renderer asks, the main process reads and writes files and runs the engines.
import { BrowserWindow, clipboard, dialog, ipcMain, shell, type IpcMainInvokeEvent } from 'electron'
import sharp from 'sharp'
import { existsSync, mkdirSync, promises as fs, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, dirname, extname, join } from 'node:path'
import { randomUUID } from 'node:crypto'
import type { ConvertTextTarget, DocBlock, GifSettings, NewHistoryEntry, OutputPolicy, Settings, VideoInfo } from '../shared/types'
import type { SlicePlan } from '../shared/slices'
import { Store } from './store'
import { saveOutput, uniqueFolder } from './output'
import { tools } from './paths'
import * as images from './engines/images'
import { compressPdf, screenOptions, type CompressOptions } from './engines/pdf'
import { probeVideo, renderGif } from './engines/media'
import { Download } from './engines/downloader'
import { writeDocument } from './engines/docwriters'
import { documentToHtml } from './engines/documents'
import { pickLine, replaceLine, type PickedLine, type ReplaceOptions } from './engines/pdfium'
import { run } from './engines/proc'

export const gifFolder = join(tmpdir(), `WizLab-GIF-${randomUUID()}`)

const filters: Record<string, Electron.FileFilter[]> = {
  pdf: [{ name: 'PDF documents', extensions: ['pdf'] }],
  images: [{ name: 'Images', extensions: images.readableImageExtensions }],
  compress: [{ name: 'Images', extensions: ['jpg', 'jpeg', 'png', 'heic', 'heif', 'tif', 'tiff', 'webp', 'bmp'] }],
  video: [{ name: 'Videos', extensions: ['mp4', 'mov', 'm4v', 'mkv', 'webm', 'avi', 'wmv', 'mpg', 'mpeg', '3gp', 'flv', 'ts', 'mts'] }],
  any: [{ name: 'PDFs, images and videos', extensions: ['pdf', ...images.readableImageExtensions, 'mp4', 'mov', 'm4v', 'mkv', 'webm', 'avi', 'wmv', 'mpg', 'mpeg', '3gp'] }],
  document: [{ name: 'Documents', extensions: ['docx', 'txt', 'html', 'htm', 'md', 'rtf', 'odt'] }]
}

const size = (path: string) => { try { return statSync(path).size } catch { return 0 } }
const message = (error: unknown) => (error instanceof Error ? error.message : String(error))

export function registerIpc(store: Store, getWindow: () => BrowserWindow | null): void {
  const policy = (): OutputPolicy => ({ folder: store.settings.outputFolder, suffix: store.settings.outputSuffix, replace: store.settings.replaceExisting })
  const handle = <A extends unknown[], R>(channel: string, fn: (event: IpcMainInvokeEvent, ...args: A) => Promise<R> | R) =>
    ipcMain.handle(channel, (event, ...args) => fn(event, ...(args as A)))

  // Settings and history
  handle('settings:get', () => store.settings)
  handle('settings:set', (_e, patch: Partial<Settings>) => store.updateSettings(patch))
  handle('history:list', () => store.history)
  handle('history:add', (_e, entry: NewHistoryEntry) => store.addHistory(entry))
  handle('history:remove', (_e, id: string) => store.removeHistory(id))
  handle('history:clear', () => store.clearHistory())
  handle('history:export', async (_e, name: string, rows: string[][]) => {
    const window = getWindow()
    const result = await dialog.showSaveDialog(window!, { defaultPath: join(store.settings.outputFolder, `${name}.csv`), filters: [{ name: 'CSV', extensions: ['csv'] }] })
    if (result.canceled || !result.filePath) return null
    const field = (s: string) => `"${s.replace(/"/g, '""')}"`
    await fs.writeFile(result.filePath, '﻿' + rows.map((r) => r.map(field).join(',')).join('\r\n') + '\r\n', 'utf8')
    return result.filePath
  })

  // Dialogs and the file system
  handle('dialog:open', async (_e, kind: string, multiple: boolean) => {
    const result = await dialog.showOpenDialog(getWindow()!, { properties: multiple ? ['openFile', 'multiSelections'] : ['openFile'], filters: filters[kind] ?? filters.any })
    return result.canceled ? [] : result.filePaths
  })
  handle('dialog:folder', async (_e, current?: string) => {
    const result = await dialog.showOpenDialog(getWindow()!, { properties: ['openDirectory', 'createDirectory'], defaultPath: current })
    return result.canceled ? null : result.filePaths[0] ?? null
  })
  handle('dialog:save', async (_e, defaultName: string, extensions: string[]) => {
    const result = await dialog.showSaveDialog(getWindow()!, { defaultPath: join(store.settings.outputFolder, defaultName), filters: [{ name: extensions[0].toUpperCase(), extensions }] })
    return result.canceled ? null : result.filePath ?? null
  })
  handle('shell:show', (_e, path: string) => { if (existsSync(path)) shell.showItemInFolder(path) })
  handle('shell:open', async (_e, path: string) => { if (existsSync(path)) await shell.openPath(path) })
  handle('files:info', (_e, paths: string[]) => paths.map((p) => ({ path: p, name: basename(p), ext: extname(p).slice(1).toLowerCase(), size: size(p), exists: existsSync(p) })))
  handle('files:read', async (_e, path: string) => new Uint8Array(await fs.readFile(path)))
  handle('files:write', async (_e, path: string, data: Uint8Array, originals: string[]) => {
    const resolved = (p: string) => p.toLowerCase().replace(/\//g, '\\')
    if (originals.some((o) => resolved(o) === resolved(path))) throw new Error('Choose a different filename to preserve the original.')
    const temporary = `${path}.${process.pid}.tmp`
    await fs.writeFile(temporary, data)
    await fs.rename(temporary, path)
    return path
  })
  handle('files:save-output', async (_e, data: Uint8Array, stem: string, ext: string, keepExisting?: boolean) =>
    saveOutput(data, stem, ext, keepExisting ? { ...policy(), replace: false } : policy()))
  handle('files:save-in', async (_e, folder: string, name: string, data: Uint8Array) => {
    await fs.mkdir(folder, { recursive: true })
    const target = join(folder, name)
    await fs.writeFile(target, data)
    return target
  })
  handle('files:unique-folder', (_e, parent: string, name: string) => uniqueFolder(parent, name))

  // Images
  handle('images:preview', async (_e, path: string, edge: number) => {
    const result = await images.preview(path, edge)
    return { data: new Uint8Array(result.data), mime: result.mime, width: result.width, height: result.height }
  })
  handle('images:dimensions', (_e, path: string) => images.dimensions(path))
  handle('images:convert', async (_e, path: string, format: images.ConverterFormat, quality: number, edge: number) => {
    const before = size(path)
    try {
      const { data, ext } = await images.convert(path, format, quality, edge)
      const output = await saveOutput(data, basename(path, extname(path)), ext, policy())
      return { input: path, output, message: 'Saved', before, after: data.length }
    } catch (error) { return { input: path, output: null, message: message(error), before, after: 0 } }
  })
  handle('images:compress', async (_e, path: string, format: 'Auto' | 'JPEG' | 'PNG', quality: number, maxEdge: number, dryRun: boolean) => {
    const before = size(path)
    try {
      const { data, ext } = await images.compressImage(path, format, quality, maxEdge)
      if (dryRun) return { input: path, output: null, message: 'Estimate', before, after: Math.min(before, data.length), preview: new Uint8Array(data) }
      if (data.length >= before) return { input: path, output: null, message: 'Already compact · original kept', before, after: before }
      const output = await saveOutput(data, basename(path, extname(path)), ext, policy())
      return { input: path, output, message: `Saved ${Math.round((1 - data.length / Math.max(1, before)) * 100)}%`, before, after: data.length }
    } catch (error) { return { input: path, output: null, message: `Error: ${message(error)}`, before, after: before } }
  })
  handle('images:slices', async (event, path: string, plan: SlicePlan, jpeg: boolean, parent: string, name: string) => {
    const folder = await uniqueFolder(parent, name)
    try {
      await images.exportSlices(path, plan, jpeg, folder, (value) => event.sender.send('splitter:progress', value))
      return folder
    } catch (error) {
      await fs.rm(folder, { recursive: true, force: true })
      throw error
    }
  })
  handle('images:encode', async (_e, data: Uint8Array, format: images.ConverterFormat, quality: number) => {
    const result = await images.encode(sharp(Buffer.from(data)), format, quality)
    return { data: new Uint8Array(result.data), ext: result.ext }
  })
  handle('images:paste', async () => {
    for (const item of await clipboard.read()) {
      const type = item.types.find((t) => t.startsWith('image/'))
      if (!type) continue
      const blob = (await item.getType(type)) as Blob
      const png = await sharp(Buffer.from(await blob.arrayBuffer())).png().toBuffer()
      const path = join(gifFolder, '..', `WizLab-Paste-${randomUUID()}`, 'Carousel.png')
      await fs.mkdir(join(path, '..'), { recursive: true })
      await fs.writeFile(path, png)
      return path
    }
    return null
  })
  handle('images:for-pdf', async (_e, paths: string[]) => {
    const pages = []
    for (const path of paths) {
      try {
        const page = await images.imageForPdf(path)
        pages.push({ data: new Uint8Array(page.data), kind: page.kind, width: page.width, height: page.height, name: basename(path) })
      } catch (error) { throw new Error(`Cannot read ${basename(path)}. ${message(error)}`) }
    }
    return pages
  })

  // PDF
  handle('pdf:compress', async (_e, data: Uint8Array, options: CompressOptions) => new Uint8Array(await compressPdf(data, options)))
  handle('pdf:compress-file', async (_e, path: string, screen: boolean, dryRun: boolean) => {
    const before = size(path)
    try {
      const data = await compressPdf(await fs.readFile(path), screenOptions(screen))
      if (dryRun) return { input: path, output: null, message: 'Estimate', before, after: Math.min(before, data.length), preview: new Uint8Array(data) }
      if (data.length >= before) return { input: path, output: null, message: 'Already compact · original kept', before, after: before }
      const output = await saveOutput(data, basename(path, extname(path)), 'pdf', policy())
      return { input: path, output, message: `Saved ${Math.round((1 - data.length / Math.max(1, before)) * 100)}%`, before, after: data.length }
    } catch (error) { return { input: path, output: null, message: `Error: ${message(error)}`, before, after: before } }
  })
  handle('pdf:from-document', async (_e, path: string) => {
    const html = await documentToHtml(path)
    const work = join(gifFolder, '..', `WizLab-Doc-${randomUUID()}`)
    await fs.mkdir(work, { recursive: true })
    const page = extname(path).toLowerCase().startsWith('.htm') ? join(dirname(path), `.wizlab-${randomUUID()}.html`) : join(work, 'document.html')
    await fs.writeFile(page, html)
    // A hidden, script-free window prints the page; only local files and embedded pictures may load.
    const print = new BrowserWindow({ show: false, webPreferences: { javascript: false, sandbox: true, partition: 'wizlab-print' } })
    print.webContents.session.webRequest.onBeforeRequest((details, done) => done({ cancel: !/^(file|data|blob):/.test(details.url) }))
    try {
      await print.loadFile(page)
      const pdf = await print.webContents.printToPDF({ pageSize: 'A4', printBackground: true, preferCSSPageSize: true })
      const out = join(work, `${basename(path, extname(path))}.pdf`)
      await fs.writeFile(out, pdf)
      return out
    } finally {
      print.destroy()
      if (page.includes('.wizlab-')) await fs.rm(page, { force: true })
    }
  })
  const recoveryDir = join(store.folder, 'recovery')
  handle('recovery:save', async (_e, data: Uint8Array, meta: Record<string, unknown>) => {
    await fs.mkdir(recoveryDir, { recursive: true })
    await fs.writeFile(join(recoveryDir, 'workspace.pdf.tmp'), data)
    await fs.rename(join(recoveryDir, 'workspace.pdf.tmp'), join(recoveryDir, 'workspace.pdf'))
    await fs.writeFile(join(recoveryDir, 'workspace.json'), JSON.stringify(meta))
  })
  handle('recovery:load', async () => {
    try {
      const meta = JSON.parse(await fs.readFile(join(recoveryDir, 'workspace.json'), 'utf8'))
      return { data: new Uint8Array(await fs.readFile(join(recoveryDir, 'workspace.pdf'))), name: String(meta.name ?? 'Untitled PDF'), source: meta.source ?? null, imported: Array.isArray(meta.imported) ? meta.imported : [] }
    } catch { return null }
  })
  handle('recovery:clear', () => fs.rm(recoveryDir, { recursive: true, force: true }))
  // Closing the window right after a change: the last version is written before WizLab quits.
  ipcMain.on('recovery:flush', (event, data: Uint8Array | null, meta: Record<string, unknown>) => {
    try {
      if (data) { mkdirSync(recoveryDir, { recursive: true }); writeFileSync(join(recoveryDir, 'workspace.pdf'), data); writeFileSync(join(recoveryDir, 'workspace.json'), JSON.stringify(meta)) }
      else rmSync(recoveryDir, { recursive: true, force: true })
    } catch { /* nothing to recover */ }
    event.returnValue = true
  })
  handle('pdf:write-document', async (_e, blocks: DocBlock[], target: ConvertTextTarget, path: string, title: string) => {
    await fs.writeFile(path, await writeDocument(blocks, target, title))
    return path
  })

  // Edit Text (PDFium)
  handle('pdfium:pick', (_e, data: Uint8Array, page: number, x: number, y: number) => pickLine(data, page, x, y))
  handle('pdfium:replace', (_e, data: Uint8Array, line: PickedLine, text: string, options?: ReplaceOptions) => replaceLine(data, line, text, options ?? {}))

  // Video to GIF
  let gifJob: AbortController | null = null
  handle('gif:probe', (_e, path: string) => probeVideo({ ffmpeg: tools.ffmpeg(), ffprobe: tools.ffprobe() }, path))
  handle('gif:render', async (event, info: VideoInfo, settings: GifSettings) => {
    gifJob?.abort()
    const job = new AbortController()
    gifJob = job
    try {
      return await renderGif({ ffmpeg: tools.ffmpeg(), ffprobe: tools.ffprobe() }, info, settings, gifFolder, (value) => event.sender.send('gif:progress', value), job.signal)
    } finally { if (gifJob === job) gifJob = null }
  })
  handle('gif:cancel', () => gifJob?.abort())
  handle('gif:save', async (_e, artifact: string, stem: string) => saveOutput(await fs.readFile(artifact), stem, 'gif', policy()))
  handle('gif:discard', async (_e, artifact: string) => { if (artifact.startsWith(gifFolder)) await fs.rm(artifact, { force: true }) })

  // Media Downloader
  let download: Download | null = null
  handle('downloader:start', (event, link: string, folder: string, format: string) => {
    if (download) throw new Error('A download is already running.')
    const job = new Download({ ytdlp: tools.ytdlp(), ffmpeg: tools.ffmpeg(), ffprobe: tools.ffprobe() }, (e) => {
      if (!event.sender.isDestroyed()) event.sender.send('downloader:event', e)
    })
    download = job
    void job.start(link, folder, format).finally(() => { if (download === job) download = null })
  })
  handle('downloader:cancel', () => download?.cancel())
  handle('downloader:update', async () => {
    try {
      const { stdout, stderr } = await run(tools.ytdlp(), ['-U'], { timeout: 180000 })
      return (stdout + stderr).trim().split(/\r?\n/).slice(-2).join(' ')
    } catch (error) {
      const e = error as { stdout?: string; stderr?: string }
      return `${e.stdout ?? ''}${e.stderr ?? ''}`.trim().split(/\r?\n/).slice(-2).join(' ') || message(error)
    }
  })
}
