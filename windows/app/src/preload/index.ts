// The only bridge between the interface and the system: a small, typed API. The interface has no direct Node access.
import { contextBridge, ipcRenderer, webUtils } from 'electron'

const invoke = (channel: string, ...args: unknown[]) => ipcRenderer.invoke(channel, ...args)
const listen = (channel: string, callback: (value: any) => void) => {
  const handler = (_event: Electron.IpcRendererEvent, value: unknown) => callback(value)
  ipcRenderer.on(channel, handler)
  return () => { ipcRenderer.removeListener(channel, handler) }
}

const api = {
  platform: process.platform,
  testMode: process.env.WIZLAB_TEST === '1',
  version: () => invoke('app:version'),
  themeChanged: () => ipcRenderer.send('app:theme-changed'),
  isDark: () => invoke('theme:dark'),
  onThemeUpdated: (cb: (dark: boolean) => void) => listen('theme:updated', cb),
  settings: {
    get: () => invoke('settings:get'),
    set: (patch: unknown) => invoke('settings:set', patch)
  },
  history: {
    list: () => invoke('history:list'),
    add: (entry: unknown) => invoke('history:add', entry),
    remove: (id: string) => invoke('history:remove', id),
    clear: () => invoke('history:clear'),
    export: (name: string, rows: string[][]) => invoke('history:export', name, rows)
  },
  dialog: {
    open: (kind: string, multiple: boolean) => invoke('dialog:open', kind, multiple),
    folder: (current?: string) => invoke('dialog:folder', current),
    save: (defaultName: string, extensions: string[]) => invoke('dialog:save', defaultName, extensions)
  },
  shell: {
    show: (path: string) => invoke('shell:show', path),
    open: (path: string) => invoke('shell:open', path)
  },
  files: {
    pathOf: (file: File) => webUtils.getPathForFile(file),
    info: (paths: string[]) => invoke('files:info', paths),
    read: (path: string) => invoke('files:read', path),
    write: (path: string, data: Uint8Array, originals: string[]) => invoke('files:write', path, data, originals),
    saveOutput: (data: Uint8Array, stem: string, ext: string, keepExisting?: boolean) => invoke('files:save-output', data, stem, ext, keepExisting),
    saveIn: (folder: string, name: string, data: Uint8Array) => invoke('files:save-in', folder, name, data),
    uniqueFolder: (parent: string, name: string) => invoke('files:unique-folder', parent, name)
  },
  images: {
    preview: (path: string, edge: number) => invoke('images:preview', path, edge),
    dimensions: (path: string) => invoke('images:dimensions', path),
    convert: (path: string, format: string, quality: number, edge: number) => invoke('images:convert', path, format, quality, edge),
    compress: (path: string, format: string, quality: number, maxEdge: number, dryRun: boolean) => invoke('images:compress', path, format, quality, maxEdge, dryRun),
    slices: (path: string, plan: unknown, jpeg: boolean, parent: string, name: string) => invoke('images:slices', path, plan, jpeg, parent, name),
    onSliceProgress: (cb: (value: number) => void) => listen('splitter:progress', cb),
    forPdf: (paths: string[]) => invoke('images:for-pdf', paths),
    encode: (data: Uint8Array, format: string, quality: number) => invoke('images:encode', data, format, quality),
    paste: () => invoke('images:paste')
  },
  pdf: {
    compress: (data: Uint8Array, options: unknown) => invoke('pdf:compress', data, options),
    compressFile: (path: string, screen: boolean, dryRun: boolean) => invoke('pdf:compress-file', path, screen, dryRun),
    writeDocument: (blocks: unknown, target: string, path: string, title: string) => invoke('pdf:write-document', blocks, target, path, title),
    fromDocument: (path: string) => invoke('pdf:from-document', path)
  },
  pdfium: {
    pick: (data: Uint8Array, page: number, x: number, y: number) => invoke('pdfium:pick', data, page, x, y),
    replace: (data: Uint8Array, line: unknown, text: string, options?: unknown) => invoke('pdfium:replace', data, line, text, options)
  },
  recovery: {
    save: (data: Uint8Array, meta: unknown) => invoke('recovery:save', data, meta),
    load: () => invoke('recovery:load'),
    clear: () => invoke('recovery:clear'),
    flush: (data: Uint8Array | null, meta: unknown) => ipcRenderer.sendSync('recovery:flush', data, meta)
  },
  gif: {
    probe: (path: string) => invoke('gif:probe', path),
    render: (info: unknown, settings: unknown) => invoke('gif:render', info, settings),
    cancel: () => invoke('gif:cancel'),
    save: (artifact: string, stem: string) => invoke('gif:save', artifact, stem),
    discard: (artifact: string) => invoke('gif:discard', artifact),
    onProgress: (cb: (value: number) => void) => listen('gif:progress', cb)
  },
  downloader: {
    start: (link: string, folder: string, format: string) => invoke('downloader:start', link, folder, format),
    cancel: () => invoke('downloader:cancel'),
    update: () => invoke('downloader:update'),
    onEvent: (cb: (event: unknown) => void) => listen('downloader:event', cb)
  }
}

contextBridge.exposeInMainWorld('wiz', api)
export type WizApi = typeof api
