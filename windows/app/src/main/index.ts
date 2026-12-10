// WizLab for Windows — main process: one window, the IPC engines and a local media protocol for video previews.
import { app, BrowserWindow, Menu, nativeTheme, net, protocol, shell, ipcMain } from 'electron'
import { createReadStream, promises as fs, statSync } from 'node:fs'
import { extname, join, resolve, sep } from 'node:path'
import { pathToFileURL } from 'node:url'
import { Readable } from 'node:stream'
import { Store } from './store'
import { gifFolder, registerIpc } from './ipc'
import { configureImages } from './engines/images'
import { configurePdfium } from './engines/pdfium'
import { binDir } from './paths'

app.setAppUserModelId('com.adzim.wizlab')
// Tests run with their own settings and history, never the user's.
if (process.env.WIZLAB_USER_DATA) app.setPath('userData', process.env.WIZLAB_USER_DATA)
protocol.registerSchemesAsPrivileged([
  { scheme: 'app', privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true } },
  { scheme: 'wiz-media', privileges: { standard: true, secure: true, stream: true, supportFetchAPI: true } }
])

/** app://wizlab/… serves the interface from out/renderer, so pdf.js can fetch its fonts, CMaps and wasm files. */
function registerAppProtocol(): void {
  const root = resolve(join(__dirname, '../renderer'))
  protocol.handle('app', (request) => {
    let path = decodeURIComponent(new URL(request.url).pathname)
    if (path === '/' || path === '') path = '/index.html'
    const file = resolve(join(root, path))
    if (file !== root && !file.startsWith(root + sep)) return new Response('Not allowed', { status: 403 })
    return net.fetch(pathToFileURL(file).toString())
  })
}

const mediaTypes: Record<string, string> = {
  mp4: 'video/mp4', m4v: 'video/mp4', mov: 'video/quicktime', webm: 'video/webm', mkv: 'video/x-matroska', ogv: 'video/ogg',
  gif: 'image/gif', png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', webp: 'image/webp', avi: 'video/x-msvideo'
}

let window: BrowserWindow | null = null

/** wiz-media://local/<encoded path> streams a local video or GIF with byte ranges, so previews can seek. */
function registerMediaProtocol(): void {
  protocol.handle('wiz-media', async (request) => {
    const path = decodeURIComponent(new URL(request.url).pathname.slice(1))
    const type = mediaTypes[extname(path).slice(1).toLowerCase()]
    if (!type) return new Response('Not allowed', { status: 403 })
    let total: number
    try { total = statSync(path).size } catch { return new Response('Not found', { status: 404 }) }
    const range = request.headers.get('range')?.match(/bytes=(\d*)-(\d*)/)
    if (range) {
      const start = range[1] ? Number(range[1]) : Math.max(0, total - Number(range[2]))
      const end = range[1] && range[2] ? Math.min(Number(range[2]), total - 1) : total - 1
      if (start >= total || start > end) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${total}` } })
      const stream = Readable.toWeb(createReadStream(path, { start, end })) as ReadableStream
      return new Response(stream, { status: 206, headers: { 'Content-Type': type, 'Content-Length': String(end - start + 1), 'Content-Range': `bytes ${start}-${end}/${total}`, 'Accept-Ranges': 'bytes' } })
    }
    const stream = Readable.toWeb(createReadStream(path)) as ReadableStream
    return new Response(stream, { status: 200, headers: { 'Content-Type': type, 'Content-Length': String(total), 'Accept-Ranges': 'bytes' } })
  })
}

function applyTheme(store: Store): void {
  const appearance = store.settings.appearance
  nativeTheme.themeSource = appearance === 'Dark' ? 'dark' : appearance === 'Light' ? 'light' : 'system'
  window?.setBackgroundColor(nativeTheme.shouldUseDarkColors ? '#17191D' : '#F4F5F8')
}

function createWindow(store: Store): void {
  window = new BrowserWindow({
    width: 1400,
    height: 880,
    minWidth: 1100,
    minHeight: 720,
    show: false,
    title: 'WizLab',
    backgroundColor: nativeTheme.shouldUseDarkColors ? '#17191D' : '#F4F5F8',
    icon: join(__dirname, '../../resources/icon.png'),
    autoHideMenuBar: true,
    webPreferences: {
      preload: join(__dirname, '../preload/index.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false
    }
  })
  window.once('ready-to-show', () => window?.show())
  window.on('closed', () => { window = null })
  // Links open in the browser, never inside WizLab.
  window.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith('https://')) void shell.openExternal(url)
    return { action: 'deny' }
  })
  window.webContents.on('will-navigate', (event) => event.preventDefault())
  if (process.env.ELECTRON_RENDERER_URL) void window.loadURL(process.env.ELECTRON_RENDERER_URL)
  else void window.loadURL('app://wizlab/index.html')
  applyTheme(store)
}

if (!app.requestSingleInstanceLock()) {
  app.quit()
} else {
  app.on('second-instance', () => {
    if (window) { if (window.isMinimized()) window.restore(); window.focus() }
  })
  app.whenReady().then(() => {
    Menu.setApplicationMenu(null)
    configureImages({ magickWasm: require.resolve('@imagemagick/magick-wasm/magick.wasm') })
    try {
      const dir = binDir(), win = process.platform === 'win32'
      configurePdfium({ pdfium: join(dir, win ? 'pdfium.dll' : 'libpdfium.dylib'), bridge: join(dir, win ? 'wizbridge.dll' : 'libwizbridge.dylib') })
    } catch (error) { console.error('Edit Text unavailable:', error) }
    const store = new Store(app.getPath('userData'), app.getPath('downloads'))
    registerAppProtocol()
    registerMediaProtocol()
    registerIpc(store, () => window)
    ipcMain.handle('app:version', () => app.getVersion())
    ipcMain.on('app:theme-changed', () => applyTheme(store))
    nativeTheme.on('updated', () => window?.webContents.send('theme:updated', nativeTheme.shouldUseDarkColors))
    ipcMain.handle('theme:dark', () => nativeTheme.shouldUseDarkColors)
    createWindow(store)
  })
  app.on('window-all-closed', () => app.quit())
  app.on('will-quit', () => { void fs.rm(gifFolder, { recursive: true, force: true }) })
}
