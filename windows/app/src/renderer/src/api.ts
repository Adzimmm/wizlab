// Typed access to the preload bridge, plus small helpers for paths, sizes and local media URLs.
import type { DocBlock, DownloadEvent, FileInfo, GifArtifact, GifSettings, HistoryEntry, ImageResult, NewHistoryEntry, Settings, VideoInfo } from '@shared/types'
import type { SlicePlan } from '@shared/slices'

export interface PickedLine { page: number; text: string; font: string; box: [number, number, number, number]; size: number; color: [number, number, number]; group: number[]; first: number; exploded: Uint8Array | null }
export interface CompressResult extends ImageResult { preview?: Uint8Array }

export interface Wiz {
  platform: string
  version(): Promise<string>
  themeChanged(): void
  isDark(): Promise<boolean>
  onThemeUpdated(cb: (dark: boolean) => void): () => void
  settings: { get(): Promise<Settings>; set(patch: Partial<Settings>): Promise<Settings> }
  history: {
    list(): Promise<HistoryEntry[]>; add(entry: NewHistoryEntry): Promise<HistoryEntry>; remove(id: string): Promise<void>
    clear(): Promise<void>; export(name: string, rows: string[][]): Promise<string | null>
  }
  dialog: { open(kind: 'pdf' | 'images' | 'compress' | 'video' | 'any' | 'document', multiple: boolean): Promise<string[]>; folder(current?: string): Promise<string | null>; save(defaultName: string, extensions: string[]): Promise<string | null> }
  shell: { show(path: string): Promise<void>; open(path: string): Promise<void> }
  files: {
    pathOf(file: File): string; info(paths: string[]): Promise<FileInfo[]>; read(path: string): Promise<Uint8Array>
    write(path: string, data: Uint8Array, originals: string[]): Promise<string>; saveOutput(data: Uint8Array, stem: string, ext: string, keepExisting?: boolean): Promise<string>
    saveIn(folder: string, name: string, data: Uint8Array): Promise<string>; uniqueFolder(parent: string, name: string): Promise<string>
  }
  images: {
    preview(path: string, edge: number): Promise<{ data: Uint8Array; mime: string; width: number; height: number }>
    dimensions(path: string): Promise<{ width: number; height: number }>
    convert(path: string, format: string, quality: number, edge: number): Promise<ImageResult>
    compress(path: string, format: string, quality: number, maxEdge: number, dryRun: boolean): Promise<CompressResult>
    slices(path: string, plan: SlicePlan, jpeg: boolean, parent: string, name: string): Promise<string>
    onSliceProgress(cb: (value: number) => void): () => void
    forPdf(paths: string[]): Promise<{ data: Uint8Array; kind: 'jpg' | 'png'; width: number; height: number; name: string }[]>
    encode(data: Uint8Array, format: string, quality: number): Promise<{ data: Uint8Array; ext: string }>
    paste(): Promise<string | null>
  }
  pdf: {
    compress(data: Uint8Array, options: { quality: number; resolution: number; maxSide: number }): Promise<Uint8Array>
    compressFile(path: string, screen: boolean, dryRun: boolean): Promise<CompressResult>
    writeDocument(blocks: DocBlock[], target: string, path: string, title: string): Promise<string>
    fromDocument(path: string): Promise<string>
  }
  gif: {
    probe(path: string): Promise<VideoInfo>; render(info: VideoInfo, settings: GifSettings): Promise<GifArtifact>; cancel(): Promise<void>
    save(artifact: string, stem: string): Promise<string>; discard(artifact: string): Promise<void>; onProgress(cb: (value: number) => void): () => void
  }
  pdfium: { pick(data: Uint8Array, page: number, x: number, y: number): Promise<PickedLine | null>; replace(data: Uint8Array, line: PickedLine, text: string, options?: { size?: number; color?: [number, number, number]; rewrite?: boolean }): Promise<{ data: Uint8Array; needsText: boolean; box: [number, number, number, number] | null }> }
  recovery: { save(data: Uint8Array, meta: { name: string; source: string | null; imported: string[] }): Promise<void>; load(): Promise<{ data: Uint8Array; name: string; source: string | null; imported: string[] } | null>; clear(): Promise<void>; flush(data: Uint8Array | null, meta: { name: string; source: string | null; imported: string[] }): boolean }
  downloader: { start(link: string, folder: string, format: string): Promise<void>; cancel(): Promise<void>; update(): Promise<string>; onEvent(cb: (event: DownloadEvent) => void): () => void }
}

export const wiz = (window as unknown as { wiz: Wiz }).wiz

export const basename = (path: string) => path.split(/[\\/]/).pop() ?? path
export const extOf = (path: string) => { const name = basename(path); const i = name.lastIndexOf('.'); return i > 0 ? name.slice(i + 1).toLowerCase() : '' }
export const stemOf = (path: string) => { const name = basename(path); const i = name.lastIndexOf('.'); return i > 0 ? name.slice(0, i) : name }

/** File sizes as Windows shows them (1 KB = 1024 bytes). */
export function formatBytes(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return 'Zero KB'
  if (n < 1024) return `${n} bytes`
  const units = ['KB', 'MB', 'GB', 'TB']
  let value = n / 1024, unit = 0
  while (value >= 1024 && unit < units.length - 1) { value /= 1024; unit++ }
  return `${value >= 100 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`
}

export const mediaUrl = (path: string) => `wiz-media://local/${encodeURIComponent(path)}`

export function blobUrl(data: Uint8Array, mime: string): string {
  return URL.createObjectURL(new Blob([data as BlobPart], { type: mime }))
}

export const percent = (before: number, after: number) => Math.round((100 * Math.max(0, before - after)) / Math.max(1, before))

export const pdfExtensions = ['pdf']
export const videoExtensions = ['mp4', 'mov', 'm4v', 'mkv', 'webm', 'avi', 'wmv', 'mpg', 'mpeg', '3gp', 'flv', 'ts', 'mts']
export const imageExtensions = ['jpg', 'jpeg', 'jpe', 'jfif', 'png', 'webp', 'tif', 'tiff', 'gif', 'svg', 'avif', 'heic', 'heif', 'bmp', 'dib', 'ico', 'icns', 'psd', 'tga', 'jp2', 'j2k',
  'cr2', 'cr3', 'nef', 'nrw', 'arw', 'dng', 'raf', 'orf', 'rw2', 'pef', 'srw', 'x3f', 'erf', 'kdc', 'dcr', 'mrw', '3fr', 'raw', 'rwl', 'iiq']
export const kindOf = (path: string): 'pdf' | 'image' | 'video' | null => {
  const ext = extOf(path)
  return pdfExtensions.includes(ext) ? 'pdf' : imageExtensions.includes(ext) ? 'image' : videoExtensions.includes(ext) ? 'video' : null
}
