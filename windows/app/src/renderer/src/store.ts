// A tiny state container (like the Mac app's ObservableObjects) and the app-wide state.
import { useSyncExternalStore } from 'react'
import type { HistoryEntry, NewHistoryEntry, Settings } from '@shared/types'
import { wiz } from './api'

export interface Store<T> {
  get(): T
  set(patch: Partial<T> | ((state: T) => Partial<T>)): void
  subscribe(listener: () => void): () => void
}

export function createStore<T extends object>(initial: T): Store<T> {
  let state = initial
  const listeners = new Set<() => void>()
  return {
    get: () => state,
    set(patch) {
      const next = typeof patch === 'function' ? patch(state) : patch
      state = { ...state, ...next }
      listeners.forEach((l) => l())
    },
    subscribe(listener) {
      listeners.add(listener)
      return () => { listeners.delete(listener) }
    }
  }
}

export function useStore<T extends object>(store: Store<T>): T {
  return useSyncExternalStore(store.subscribe, store.get)
}

export interface AppState {
  selected: string
  compressorCategory: 'Image' | 'PDF'
  imageInbox: string[]
  selectedImage: string | null
  pdfFocus: boolean
  settings: Settings
  history: HistoryEntry[]
  dark: boolean
  version: string
}

export const app = createStore<AppState>({
  selected: 'home',
  compressorCategory: 'Image',
  imageInbox: [],
  selectedImage: null,
  pdfFocus: false,
  settings: null as unknown as Settings,
  history: [],
  dark: false,
  version: ''
})

export const imageSections = ['image', 'raw', 'enhance', 'gif', 'splitter', 'compressor']

export function sectionOf(state: AppState): string {
  if (state.selected === 'pdf' || (state.selected === 'compressor' && state.compressorCategory === 'PDF')) return 'pdf'
  if (imageSections.includes(state.selected)) return 'image'
  return state.selected
}

export function pageTitle(state: AppState): string {
  switch (state.selected) {
    case 'home': return 'Workspace'
    case 'pdf': return 'PDF Tools'
    case 'image': return 'Image Tools'
    case 'downloader': return 'Media Downloader'
    case 'history': return 'History'
    case 'settings': return 'Settings'
    case 'compressor': return state.compressorCategory === 'PDF' ? 'Compress PDF' : 'Compress Images'
    case 'splitter': return 'Image Splitter'
    case 'gif': return 'Video to GIF'
    case 'raw': return 'Image Converter'
    case 'enhance': return 'Image Enhancer'
    default: return 'Image Tools'
  }
}

export const navigate = (selected: string) => app.set({ selected, pdfFocus: selected === 'pdf' ? app.get().pdfFocus : false })

export async function updateSettings(patch: Partial<Settings>): Promise<void> {
  app.set((s) => ({ settings: { ...s.settings, ...patch } }))
  const saved = await wiz.settings.set(patch)
  app.set({ settings: saved })
  if ('appearance' in patch) wiz.themeChanged()
}

export async function chooseOutputFolder(): Promise<void> {
  const folder = await wiz.dialog.folder(app.get().settings.outputFolder)
  if (folder) await updateSettings({ outputFolder: folder })
}

export function policySettings() {
  const s = app.get().settings
  return { folder: s.outputFolder, suffix: s.outputSuffix, replace: s.replaceExisting }
}

export async function addHistory(entry: NewHistoryEntry): Promise<void> {
  const saved = await wiz.history.add(entry)
  app.set((s) => ({ history: [saved, ...s.history].slice(0, 500) }))
}

export function addImagesToInbox(paths: string[]): void {
  const state = app.get()
  const inbox = [...state.imageInbox]
  let first: string | null = null
  for (const p of paths) if (!inbox.includes(p)) { inbox.push(p); first ??= p }
  app.set({ imageInbox: inbox, selectedImage: first ?? state.selectedImage ?? inbox[0] ?? null })
}

// Alerts and confirmations (one at a time, like a sheet).
export interface DialogRequest {
  title: string
  message?: string
  buttons: { label: string; role?: 'destructive' | 'cancel' | 'primary' }[]
  resolve: (index: number) => void
}
export const dialogs = createStore<{ current: DialogRequest | null }>({ current: null })

export function ask(title: string, message: string | undefined, buttons: DialogRequest['buttons']): Promise<number> {
  return new Promise((resolve) => dialogs.set({ current: { title, message, buttons, resolve } }))
}
export const alertUser = (title: string, message?: string) => ask(title, message, [{ label: 'OK', role: 'primary' }]).then(() => undefined)
