// Types shared by the main process, the preload bridge and the renderer.

export type Appearance = 'Light' | 'Dark' | 'System'

export interface Settings {
  appearance: Appearance
  accentHex: string
  outputFolder: string
  outputSuffix: string
  replaceExisting: boolean
  defaultImageFormat: 'PNG' | 'JPEG'
  imageQuality: number
  pdfScreen: boolean
  favoriteTools: string[]
  savedColors: string
  downloaderAudio: boolean
  downloaderVideoFormat: string
  downloaderAudioFormat: string
  downloaderFolder: string
  pdfCompressPreset: number
  pdfCompressQuality: number
  pdfCompressResolution: number
  pdfCompressMaxSide: number
  splitterCount: number
  splitterFormat: 'PNG' | 'JPEG'
}

export interface HistoryEntry {
  id: string
  date: string
  tool: string
  input: string
  output: string | null
  result: string
  before: number
  after: number
  inputs?: string[]
  settings?: Record<string, string>
}

export type NewHistoryEntry = Omit<HistoryEntry, 'id' | 'date'>

export interface OutputPolicy {
  folder: string
  suffix: string
  replace: boolean
}

export interface FileInfo {
  path: string
  name: string
  ext: string
  size: number
  exists: boolean
}

export type DownloadEvent =
  | { kind: 'progress'; value: number; message: string }
  | { kind: 'processing'; message: string }
  | { kind: 'success'; message: string; file?: string }
  | { kind: 'error'; message: string }
  | { kind: 'detail'; message: string }
  | { kind: 'engine'; message: string }
  | { kind: 'exit'; ok: boolean; cancelled: boolean }

export interface VideoInfo {
  path: string
  duration: number
  width: number
  height: number
}

export interface GifSettings {
  start: number
  end: number
  maxEdge: number
  fps: number
  loop: boolean
}

export interface GifArtifact {
  path: string
  bytes: number
  width: number
  height: number
  frames: number
  settings: GifSettings
}

export interface ImageResult {
  input: string
  output: string | null
  message: string
  before: number
  after: number
}

export interface DocRun {
  text: string
  bold?: boolean
  italic?: boolean
  size?: number
}

export interface DocBlock {
  kind: 'heading' | 'paragraph' | 'pagebreak'
  level?: number
  runs?: DocRun[]
}

export type ConvertTextTarget = 'docx' | 'odt' | 'rtf' | 'txt' | 'html' | 'md'
