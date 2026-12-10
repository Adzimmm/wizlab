// Settings and history, saved as JSON in the user data folder (%APPDATA%\WizLab on Windows).
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
import type { HistoryEntry, NewHistoryEntry, Settings } from '../shared/types'
import { accentPresets } from '../shared/theme'

const VIDEO = ['MP4', 'MOV', 'MKV']
const AUDIO = ['MP3', 'WAV']

export function defaultSettings(downloads: string): Settings {
  return {
    appearance: 'System',
    accentHex: '#0057B8',
    outputFolder: downloads,
    outputSuffix: '_WiseLab',
    replaceExisting: false,
    defaultImageFormat: 'PNG',
    imageQuality: 0.8,
    pdfScreen: true,
    favoriteTools: [],
    savedColors: '',
    downloaderAudio: false,
    downloaderVideoFormat: 'MP4',
    downloaderAudioFormat: 'MP3',
    downloaderFolder: downloads,
    pdfCompressPreset: 1,
    pdfCompressQuality: 0.65,
    pdfCompressResolution: 144,
    pdfCompressMaxSide: 2400,
    splitterCount: 5,
    splitterFormat: 'PNG'
  }
}

const clamp = (value: unknown, low: number, high: number, fallback: number): number =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : fallback

/** Keeps only known keys with valid values; anything else falls back to the default. */
export function sanitize(input: Partial<Settings>, base: Settings): Settings {
  const s = { ...base, ...input }
  return {
    appearance: ['Light', 'Dark', 'System'].includes(s.appearance) ? s.appearance : base.appearance,
    accentHex: accentPresets.some((p) => p.light === s.accentHex) ? s.accentHex : '#0057B8',
    outputFolder: typeof s.outputFolder === 'string' && s.outputFolder ? s.outputFolder : base.outputFolder,
    outputSuffix: typeof s.outputSuffix === 'string' ? s.outputSuffix.slice(0, 60) : base.outputSuffix,
    replaceExisting: Boolean(s.replaceExisting),
    defaultImageFormat: s.defaultImageFormat === 'JPEG' ? 'JPEG' : 'PNG',
    imageQuality: clamp(s.imageQuality, 0.1, 1, 0.8),
    pdfScreen: s.pdfScreen !== false,
    favoriteTools: Array.isArray(s.favoriteTools) ? s.favoriteTools.filter((x) => typeof x === 'string').slice(0, 50) : [],
    savedColors: typeof s.savedColors === 'string' ? s.savedColors.slice(0, 2000) : '',
    downloaderAudio: Boolean(s.downloaderAudio),
    downloaderVideoFormat: VIDEO.includes(s.downloaderVideoFormat) ? s.downloaderVideoFormat : 'MP4',
    downloaderAudioFormat: AUDIO.includes(s.downloaderAudioFormat) ? s.downloaderAudioFormat : 'MP3',
    downloaderFolder: typeof s.downloaderFolder === 'string' && s.downloaderFolder ? s.downloaderFolder : base.downloaderFolder,
    pdfCompressPreset: Math.round(clamp(s.pdfCompressPreset, 0, 3, 1)),
    pdfCompressQuality: clamp(s.pdfCompressQuality, 0.3, 0.95, 0.65),
    pdfCompressResolution: [72, 96, 144, 200, 300].includes(s.pdfCompressResolution) ? s.pdfCompressResolution : 144,
    pdfCompressMaxSide: Math.round(clamp(s.pdfCompressMaxSide, 600, 8000, 2400)),
    splitterCount: Math.round(clamp(s.splitterCount, 1, 100, 5)),
    splitterFormat: s.splitterFormat === 'JPEG' ? 'JPEG' : 'PNG'
  }
}

function readJson<T>(file: string): T | undefined {
  try {
    return JSON.parse(readFileSync(file, 'utf8')) as T
  } catch {
    return undefined
  }
}

function writeJson(file: string, value: unknown): void {
  const temporary = `${file}.tmp`
  writeFileSync(temporary, JSON.stringify(value, null, 1))
  renameSync(temporary, file)
}

export class Store {
  settings: Settings
  history: HistoryEntry[]
  private readonly settingsFile: string
  private readonly historyFile: string

  constructor(readonly folder: string, downloads: string) {
    mkdirSync(folder, { recursive: true })
    this.settingsFile = join(folder, 'settings.json')
    this.historyFile = join(folder, 'history.json')
    const base = defaultSettings(downloads)
    this.settings = sanitize(readJson<Partial<Settings>>(this.settingsFile) ?? {}, base)
    const saved = readJson<HistoryEntry[]>(this.historyFile)
    this.history = Array.isArray(saved) ? saved.filter((e) => e && typeof e.tool === 'string' && typeof e.input === 'string').slice(0, 500) : []
  }

  updateSettings(patch: Partial<Settings>): Settings {
    this.settings = sanitize(patch, this.settings)
    this.persist(this.settingsFile, this.settings)
    return this.settings
  }

  addHistory(entry: NewHistoryEntry): HistoryEntry {
    const full: HistoryEntry = { ...entry, id: randomUUID(), date: new Date().toISOString() }
    this.history = [full, ...this.history].slice(0, 500)
    this.persist(this.historyFile, this.history)
    return full
  }

  removeHistory(id: string): void {
    this.history = this.history.filter((e) => e.id !== id)
    this.persist(this.historyFile, this.history)
  }

  clearHistory(): void {
    this.history = []
    this.persist(this.historyFile, this.history)
  }

  private persist(file: string, value: unknown): void {
    try {
      mkdirSync(this.folder, { recursive: true })
      writeJson(file, value)
    } catch (error) {
      console.error('WizLab could not save', file, error)
    }
  }
}
