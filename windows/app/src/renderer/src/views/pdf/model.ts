// The PDF workspace document (PDFWorkspaceModel): pages are kept with pdf-lib; every change is one undo step.
import { PDFDocument, degrees } from 'pdf-lib'
import { addHistory, alertUser, app, ask, createStore } from '../../store'
import { basename, extOf, formatBytes, kindOf, stemOf, wiz } from '../../api'
import { exportPageImage, extractBlocks, loadPdf } from './render'
import { ocrPage } from './ocr'

export type PdfTool = 'edit' | 'organize' | 'compress' | 'convert'
export const convertTargets = [
  { id: 'docx', label: 'Word (.docx)', ext: 'docx', icon: 'doc.richtext' },
  { id: 'odt', label: 'OpenDocument (.odt)', ext: 'odt', icon: 'doc.richtext' },
  { id: 'rtf', label: 'Rich Text (.rtf)', ext: 'rtf', icon: 'doc.plaintext' },
  { id: 'txt', label: 'Plain text (.txt)', ext: 'txt', icon: 'doc.plaintext' },
  { id: 'html', label: 'Web page (.html)', ext: 'html', icon: 'globe' },
  { id: 'md', label: 'Markdown (.md)', ext: 'md', icon: 'doc.plaintext' },
  { id: 'png', label: 'PNG images', ext: 'png', icon: 'photo', image: 'image/png' },
  { id: 'jpeg', label: 'JPEG images', ext: 'jpg', icon: 'photo', image: 'image/jpeg' },
  { id: 'webp', label: 'WebP images', ext: 'webp', icon: 'photo', image: 'image/webp' },
  { id: 'tiff', label: 'TIFF images', ext: 'tiff', icon: 'photo', image: 'tiff' }
] as const
export type ConvertTarget = (typeof convertTargets)[number]['id']

export interface PdfState {
  bytes: Uint8Array | null; count: number; revision: number; name: string; source: string | null; imported: string[]
  selection: number[]; hasUnsavedChanges: boolean; busy: boolean; status: string; undo: Uint8Array[]; redo: Uint8Array[]
  tool: PdfTool; compressed: Uint8Array | null; originalBytes: number; showCompressed: boolean
  range: string; groupedSplit: boolean; groupRanges: string; groupNames: string; convertTarget: ConvertTarget; convertSelected: boolean; convertOcr: boolean; recoveryStatus: string
}

export const pdf = createStore<PdfState>({
  bytes: null, count: 0, revision: 0, name: 'Untitled PDF', source: null, imported: [], selection: [], hasUnsavedChanges: false,
  busy: false, status: 'Drop a PDF to begin.', undo: [], redo: [], tool: 'edit', compressed: null, originalBytes: 0, showCompressed: false,
  range: '', groupedSplit: false, groupRanges: '', groupNames: '', convertTarget: 'docx', convertSelected: false, convertOcr: true, recoveryStatus: 'Autosave ready'
})

const clean = (e: unknown) => (e instanceof Error ? e.message : String(e)).replace(/^Error invoking remote method '[^']+': (\w*Error: )?/, '')
const fail = (message: string) => void alertUser('PDF Tools', message)

export const indices = (s = pdf.get()) => (s.selection.length ? [...s.selection].sort((a, b) => a - b) : Array.from({ length: s.count }, (_, i) => i))

async function current(): Promise<PDFDocument> {
  const { bytes } = pdf.get()
  return bytes ? PDFDocument.load(bytes, { updateMetadata: false }) : PDFDocument.create()
}

/** Applies a change as one undo step; the compression preview and exports are cleared, as on the Mac. */
async function commit(doc: PDFDocument, status: string, extra: Partial<PdfState> = {}, undo = true): Promise<void> {
  const before = pdf.get().bytes
  const bytes = await doc.save({ updateFieldAppearances: false })
  pdf.set((s) => ({
    bytes, count: doc.getPageCount(), revision: s.revision + 1, undo: undo ? [...s.undo, before ?? new Uint8Array()].slice(-20) : s.undo, redo: undo ? [] : s.redo,
    hasUnsavedChanges: true, compressed: null, showCompressed: false, status, ...extra
  }))
}

/** One change to the document. `undo: false` folds it into the previous undo step (typing a comment, restyling one mark). */
export async function edit(change: (doc: PDFDocument) => unknown, status = 'Changes ready. Save to export a copy.', undo = true): Promise<void> {
  if (pdf.get().busy) return
  pdf.set({ busy: true })
  try {
    const doc = await current()
    await change(doc)
    await commit(doc, status, {}, undo)
  } catch (error) { fail(clean(error)) }
  pdf.set({ busy: false })
}

export async function pdfAdd(paths: string[]): Promise<void> {
  if (pdf.get().busy || !paths.length) return
  const s0 = pdf.get()
  const openingOriginal = s0.count === 0 && paths.length === 1 && extOf(paths[0]) === 'pdf'
  pdf.set({ busy: true, status: 'Opening…' })
  try {
    const doc = await current()
    let added = 0
    const imagePaths = paths.filter((p) => kindOf(p) === 'image')
    const images = imagePaths.length ? await wiz.images.forPdf(imagePaths) : []
    for (const path of paths) {
      if (extOf(path) === 'pdf') {
        const data = await wiz.files.read(path)
        let source: PDFDocument
        try { source = await PDFDocument.load(data, { updateMetadata: false }) } catch (error) {
          if (String(error).includes('encrypted')) throw new Error(`${basename(path)} is protected with a password. Open an unlocked copy, then add it here.`)
          throw new Error(`Cannot open ${basename(path)}.`)
        }
        const pages = await doc.copyPages(source, source.getPageIndices())
        pages.forEach((p) => doc.addPage(p)); added += pages.length
      } else if (kindOf(path) === 'image') {
        const image = images.find((i) => i.name === basename(path))
        if (!image) throw new Error(`Cannot read ${basename(path)}. Choose a PDF or supported image.`)
        const embedded = image.kind === 'jpg' ? await doc.embedJpg(image.data) : await doc.embedPng(image.data)
        const page = doc.addPage([image.width, image.height])
        page.drawImage(embedded, { x: 0, y: 0, width: image.width, height: image.height }); added++
      } else throw new Error(`Cannot read ${basename(path)}. Choose a PDF or supported image.`)
    }
    if (!added) throw new Error('No readable pages found.')
    const naming: Partial<PdfState> = s0.count === 0 ? { source: paths[0], name: stemOf(paths[0]) } : {}
    await commit(doc, `${doc.getPageCount()} pages ready. Originals stay unchanged.`, { ...naming, imported: [...new Set([...s0.imported, ...paths])], selection: [] })
    if (openingOriginal) pdf.set({ hasUnsavedChanges: false, undo: [] })
  } catch (error) { fail(clean(error)) }
  pdf.set({ busy: false })
}

export async function pdfChoose(images = false): Promise<void> {
  const paths = await wiz.dialog.open(images ? 'images' : 'pdf', true)
  if (paths.length) await pdfAdd(paths)
}

export const rotatePages = () => edit((doc) => {
  for (const i of indices()) { const p = doc.getPage(i); p.setRotation(degrees((p.getRotation().angle + 90) % 360)) }
})

export async function deletePages(): Promise<void> {
  const s = pdf.get()
  if (!s.selection.length || s.selection.length >= s.count) { fail('Select pages to remove and keep at least one page.'); return }
  const remove = [...s.selection].sort((a, b) => b - a)
  await edit((doc) => { for (const i of remove) doc.removePage(i) })
  pdf.set({ selection: [] })
}

/** Moves page `from` so it sits before page `target` (target = count moves it to the end). */
export async function movePage(from: number, target: number): Promise<void> {
  const s = pdf.get()
  if (from === target || from < 0 || from >= s.count || target < 0 || target > s.count) return
  const destination = target > from ? target - 1 : target
  if (destination === from) return
  await edit((doc) => { const page = doc.getPage(from); doc.removePage(from); doc.insertPage(destination, page) })
  pdf.set({ selection: [destination] })
}

export function undoRedo(undo: boolean): void {
  const s = pdf.get()
  const stack = undo ? s.undo : s.redo
  if (!stack.length || s.busy) return
  const data = stack[stack.length - 1]
  const currentBytes = s.bytes ?? new Uint8Array()
  void (async () => {
    const count = data.length ? (await PDFDocument.load(data, { updateMetadata: false })).getPageCount() : 0
    pdf.set((p) => ({
      bytes: data.length ? data : null, count, revision: p.revision + 1, selection: [], hasUnsavedChanges: true, compressed: null, showCompressed: false,
      undo: undo ? p.undo.slice(0, -1) : [...p.undo, currentBytes], redo: undo ? [...p.redo, currentBytes] : p.redo.slice(0, -1),
      status: undo ? 'Change undone.' : 'Change restored.'
    }))
  })()
}

export function parseRange(text: string, count: number): number[] {
  const result = new Set<number>()
  for (const component of text.replace(/[–—]/g, '-').split(',')) {
    const parts = component.trim().split('-')
    const first = Number(parts[0]?.trim())
    if (parts.length < 1 || parts.length > 2 || !Number.isInteger(first) || first < 1 || first > count || parts[0].trim() === '') throw new Error('Use page numbers such as 1–3, 5 (type a hyphen for ranges).')
    const last = parts.length === 2 ? Number(parts[1].trim()) : first
    if (!Number.isInteger(last) || last < first || last > count || (parts.length === 2 && parts[1].trim() === '')) throw new Error('Page range is outside this document.')
    for (let p = first; p <= last; p++) result.add(p - 1)
  }
  return [...result].sort((a, b) => a - b)
}

export function applyRange(): void {
  try { pdf.set({ selection: parseRange(pdf.get().range, pdf.get().count) }) } catch (error) { fail(clean(error)) }
}

export function clearDocument(): void {
  pdf.set((s) => ({ bytes: null, count: 0, revision: s.revision + 1, selection: [], undo: [], redo: [], source: null, imported: [], name: 'Untitled PDF',
    hasUnsavedChanges: false, compressed: null, showCompressed: false, status: 'Drop a PDF to begin.' }))
}

/** Save writes a copy; the original file is never overwritten. */
export async function saveAs(): Promise<boolean> {
  const s = pdf.get()
  if (!s.count || !s.bytes || s.busy) return false
  const path = await wiz.dialog.save(`${s.name}_WizLab.pdf`, ['pdf'])
  if (!path) return false
  const data = s.showCompressed && s.compressed ? s.compressed : s.bytes
  try {
    await wiz.files.write(path, data, s.imported)
    pdf.set({ status: `Saved ${basename(path)}.`, hasUnsavedChanges: false })
    await addHistory({ tool: 'PDF Workspace', input: s.source ?? path, output: path, result: `Saved ${s.count} pages`, before: 0, after: data.length })
    return true
  } catch (error) { fail(clean(error)); return false }
}

export async function closeDocument(): Promise<void> {
  const s = pdf.get()
  if (s.busy) return
  if (s.hasUnsavedChanges) {
    const choice = await ask('Save changes before closing?', 'Save a new copy of this PDF, discard workspace changes, or continue editing.',
      [{ label: 'Save', role: 'primary' }, { label: 'Discard', role: 'destructive' }, { label: 'Cancel', role: 'cancel' }])
    if (choice === 2) return
    if (choice === 0 && !(await saveAs())) return
  }
  clearDocument()
}

export async function compressPreview(): Promise<void> {
  const s = pdf.get()
  if (!s.bytes || s.busy) return
  const settings = app.get().settings
  pdf.set({ busy: true, status: 'Preparing compression preview…', originalBytes: s.bytes.length })
  try {
    const result = await wiz.pdf.compress(s.bytes, { quality: settings.pdfCompressQuality, resolution: settings.pdfCompressResolution, maxSide: settings.pdfCompressMaxSide })
    const compressed = result.length < s.bytes.length ? result : s.bytes
    pdf.set({ compressed, showCompressed: true, hasUnsavedChanges: true,
      status: `${formatBytes(s.bytes.length)} → ${formatBytes(compressed.length)} · ${Math.round(100 * (1 - compressed.length / s.bytes.length))}% smaller. Save to keep the result.` })
  } catch (error) { fail(clean(error)); pdf.set({ status: 'Compression failed. Your document is unchanged.' }) }
  pdf.set({ busy: false })
}

export async function exportSplit(): Promise<void> {
  const s = pdf.get()
  if (!s.bytes || s.busy) return
  if (s.groupedSplit) return exportGroups()
  const pages = indices(s)
  pdf.set({ busy: true, status: `Exporting ${pages.length} pages…` })
  const outputs: string[] = []
  let error: string | null = null
  try {
    const source = await PDFDocument.load(s.bytes, { updateMetadata: false })
    for (const i of pages) {
      const one = await PDFDocument.create()
      const [page] = await one.copyPages(source, [i]); one.addPage(page)
      const data = await one.save()
      const out = await wiz.files.saveOutput(data, `${s.name}_page_${i + 1}`, 'pdf')
      outputs.push(out)
      await addHistory({ tool: 'Split PDF', input: s.source ?? out, output: out, result: 'Exported page', before: s.bytes.length, after: data.length })
    }
  } catch (e) { error = clean(e) }
  pdf.set({ busy: false, status: `${outputs.length} files saved.` + (error ? ' Export stopped; completed files were kept.' : '') })
  if (error) fail(error)
  else if (outputs[0]) void wiz.shell.show(outputs[0])
}

async function exportGroups(): Promise<void> {
  const s = pdf.get()
  let groups: number[][]
  try { groups = s.groupRanges.replace(/[–—]/g, '-').split(',').map((g) => parseRange(g, s.count)) } catch (e) { fail(clean(e)); return }
  const names = s.groupNames.split(/\r?\n/)
  pdf.set({ busy: true, status: `Exporting ${groups.length} groups…` })
  const outputs: string[] = []
  let error: string | null = null
  try {
    const source = await PDFDocument.load(s.bytes!, { updateMetadata: false })
    for (const [index, pages] of groups.entries()) {
      const out = await PDFDocument.create()
      for (const page of await out.copyPages(source, pages)) out.addPage(page)
      const custom = (names[index] ?? '').trim().replace(/[\\/:*?"<>|]/g, '-')
      const data = await out.save()
      const saved = await wiz.files.saveOutput(data, custom || `${s.name}_group_${index + 1}`, 'pdf', true)
      outputs.push(saved)
      await addHistory({ tool: 'Split PDF', input: s.source ?? saved, output: saved, result: 'Exported group', before: s.bytes!.length, after: data.length })
    }
  } catch (e) { error = clean(e) }
  pdf.set({ busy: false, status: `${outputs.length} grouped PDFs saved.` + (error ? ' Export stopped; completed files kept.' : '') })
  if (error) fail(error)
  else if (outputs[0]) void wiz.shell.show(outputs[0])
}

export async function runConvert(): Promise<void> {
  const s = pdf.get()
  if (!s.bytes || s.busy) return
  const target = convertTargets.find((t) => t.id === s.convertTarget)!
  const pages = s.convertSelected && s.selection.length ? [...s.selection].sort((a, b) => a - b) : Array.from({ length: s.count }, (_, i) => i)
  const base = s.name
  const isImage = 'image' in target
  let folder: string | null = null, file: string | null = null
  if (isImage) { folder = await wiz.dialog.folder(app.get().settings.outputFolder); if (!folder) return }
  else { file = await wiz.dialog.save(`${base}.${target.ext}`, [target.ext]); if (!file) return }
  pdf.set({ busy: true, status: `Converting to ${target.label}…` })
  try {
    const made: string[] = []
    if (isImage) {
      const doc = await loadPdf(s.bytes)
      try {
        for (const i of pages) {
          let data = await exportPageImage(doc, i, target.image === 'tiff' ? 'image/png' : target.image, 0.9)
          if (target.image === 'tiff') data = (await wiz.images.encode(data, 'TIFF', 0.9)).data
          made.push(await wiz.files.saveIn(folder!, `${base}-page-${i + 1}.${target.ext}`, data))
        }
      } finally { void doc.loadingTask.destroy() }
    } else {
      const blocks = await extractBlocks(s.bytes, pages, s.convertOcr ? ocrPage : undefined)
      if (!blocks.some((b) => b.runs?.some((r) => r.text.trim()))) throw new Error(s.convertOcr ? 'No text was found on these pages.' : 'No text was found on these pages. Turn on “Read scanned pages with OCR” for scans.')
      made.push(await wiz.pdf.writeDocument(blocks, target.id, file!, base))
    }
    pdf.set({ status: `Converted to ${target.label}: ${made.length === 1 ? basename(made[0]) : `${made.length} files`}` })
    if (made[0]) void wiz.shell.show(made[0])
  } catch (error) { fail(clean(error)) }
  pdf.set({ busy: false })
}

/** Word, RTF, text, web page, Markdown or OpenDocument → A4 PDF pages added to this PDF. */
export async function importDocument(): Promise<void> {
  if (pdf.get().busy) return
  const [path] = await wiz.dialog.open('document', false)
  if (!path) return
  pdf.set({ busy: true, status: `Converting ${basename(path)}…` })
  let made: string | null = null
  try { made = await wiz.pdf.fromDocument(path) } catch (error) { fail(clean(error)) }
  pdf.set({ busy: false })
  if (made) { await pdfAdd([made]); pdf.set({ status: `${basename(path)} was added as PDF pages.` }) }
}

// Autosave: the workspace is kept in the user data folder and comes back after a crash or restart.
let recoveryTimer = 0, pending = false
window.addEventListener('beforeunload', () => {
  if (!pending) return
  const now = pdf.get()
  wiz.recovery.flush(now.bytes && now.count > 0 ? now.bytes : null, { name: now.name, source: now.source, imported: now.imported })
})
export function startRecovery(): void {
  let last = -1
  void wiz.recovery.load().then(async (saved) => {
    if (saved && !pdf.get().count) {
      const count = (await PDFDocument.load(saved.data, { updateMetadata: false })).getPageCount()
      pdf.set((s) => ({ bytes: saved.data, count, revision: s.revision + 1, name: saved.name, source: saved.source, imported: saved.imported,
        hasUnsavedChanges: true, status: `Recovered ${count} page${count === 1 ? "" : "s"} from your last session.`, recoveryStatus: 'Recovered' }))
    }
    last = pdf.get().revision
    pdf.subscribe(() => {
      const s = pdf.get()
      if (s.revision === last) return
      last = s.revision
      window.clearTimeout(recoveryTimer); pending = true
      recoveryTimer = window.setTimeout(() => { pending = false
        const now = pdf.get()
        const job = now.bytes && now.count > 0 ? wiz.recovery.save(now.bytes, { name: now.name, source: now.source, imported: now.imported }) : wiz.recovery.clear()
        void job.then(() => pdf.set({ recoveryStatus: now.bytes && now.count > 0 ? `Autosaved ${new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' })}` : 'Autosave ready' })).catch(() => pdf.set({ recoveryStatus: 'Autosave unavailable' }))
      }, 1500)
    })
  }).catch(() => undefined)
}

/** A change made outside pdf-lib (PDFium Edit Text): the new bytes become one undo step. */
export async function applyBytes(produce: (bytes: Uint8Array) => Promise<Uint8Array>, status: string): Promise<boolean> {
  const s = pdf.get()
  if (s.busy || !s.bytes) return false
  pdf.set({ busy: true })
  let ok = false
  try {
    const doc = await PDFDocument.load(await produce(s.bytes), { updateMetadata: false })
    await commit(doc, status)
    ok = true
  } catch (error) { fail(clean(error)) }
  pdf.set({ busy: false })
  return ok
}
