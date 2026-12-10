// pdf.js: page pictures for thumbnails, the viewer and image export, and the text for document conversion.
import * as pdfjs from 'pdfjs-dist'
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url'
import type { DocBlock, DocRun } from '@shared/types'

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl
const asset = (path: string) => new URL(path, document.baseURI).href

export function loadPdf(data: Uint8Array): Promise<pdfjs.PDFDocumentProxy> {
  return pdfjs.getDocument({
    data: data.slice(), // pdf.js takes ownership of the buffer it is given
    cMapUrl: asset('pdfjs/cmaps/'), cMapPacked: true, standardFontDataUrl: asset('pdfjs/standard_fonts/'),
    wasmUrl: asset('pdfjs/wasm/'), iccUrl: asset('pdfjs/iccs/'), enableXfa: false
  }).promise
}

/** One pdf.js document per document version, shared by every thumbnail and page of that version. */
const documents = new Map<string, Promise<pdfjs.PDFDocumentProxy>>()
export function pdfFor(key: string, data: Uint8Array): Promise<pdfjs.PDFDocumentProxy> {
  let doc = documents.get(key)
  if (!doc) {
    doc = loadPdf(data)
    documents.set(key, doc)
    // Keep a few recent versions (current, its comparison and the previous one); destroy the rest.
    while (documents.size > 4) {
      const oldest = documents.keys().next().value as string
      void documents.get(oldest)?.then((d) => d.loadingTask.destroy()).catch(() => undefined)
      documents.delete(oldest)
    }
  }
  return doc
}

// Rendering runs one page at a time so scrolling stays smooth.
let queue: Promise<unknown> = Promise.resolve()
function serial<T>(task: () => Promise<T>): Promise<T> {
  const next = queue.then(task, task)
  queue = next.catch(() => undefined)
  return next
}

export async function renderToCanvas(doc: pdfjs.PDFDocumentProxy, index: number, width: number): Promise<HTMLCanvasElement> {
  return serial(async () => {
    const page = await doc.getPage(index + 1)
    const base = page.getViewport({ scale: 1 })
    const scale = width / base.width
    const viewport = page.getViewport({ scale })
    const canvas = document.createElement('canvas')
    canvas.width = Math.max(1, Math.round(viewport.width))
    canvas.height = Math.max(1, Math.round(viewport.height))
    const context = canvas.getContext('2d')!
    context.fillStyle = '#ffffff'
    context.fillRect(0, 0, canvas.width, canvas.height)
    await page.render({ canvas, viewport }).promise
    page.cleanup()
    return canvas
  })
}

export const canvasBlob = (canvas: HTMLCanvasElement, type = 'image/png', quality?: number) =>
  new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Could not encode the page picture.'))), type, quality))

const cache = new Map<string, Promise<string>>()
/** A blob URL of page `index` at `width` pixels, cached per document version. */
export function pageImage(key: string, data: Uint8Array, index: number, width: number): Promise<string> {
  const id = `${key}:${index}:${width}`
  let hit = cache.get(id)
  if (!hit) {
    hit = pdfFor(key, data).then((doc) => renderToCanvas(doc, index, width * window.devicePixelRatio)).then((c) => canvasBlob(c)).then((b) => URL.createObjectURL(b))
    cache.set(id, hit)
    hit.catch(() => cache.delete(id))
  }
  return hit
}
/** Frees the pictures of versions that are no longer shown. */
export function forgetVersions(keep: string[]): void {
  for (const [id, url] of cache) {
    if (!keep.some((k) => id.startsWith(k + ':'))) { void url.then((u) => URL.revokeObjectURL(u)).catch(() => undefined); cache.delete(id) }
  }
}

export async function pageSizes(key: string, data: Uint8Array): Promise<{ width: number; height: number }[]> {
  const doc = await pdfFor(key, data)
  const sizes = []
  for (let i = 1; i <= doc.numPages; i++) {
    const v = (await doc.getPage(i)).getViewport({ scale: 1 })
    sizes.push({ width: v.width, height: v.height })
  }
  return sizes
}

export async function renderFirstPage(data: Uint8Array): Promise<string | null> {
  const doc = await loadPdf(data)
  try {
    const canvas = await renderToCanvas(doc, 0, 480)
    return URL.createObjectURL(await canvasBlob(canvas))
  } finally { void doc.loadingTask.destroy() }
}

/** Long side about 2400 px, like PDFConvertEngine (scale 1–4 of the page size in points). */
export async function exportPageImage(doc: pdfjs.PDFDocumentProxy, index: number, type: string, quality?: number): Promise<Uint8Array> {
  const page = await doc.getPage(index + 1)
  const v = page.getViewport({ scale: 1 })
  const scale = Math.min(4, Math.max(1, 2400 / Math.max(v.width, v.height)))
  const canvas = await renderToCanvas(doc, index, v.width * scale)
  return new Uint8Array(await (await canvasBlob(canvas, type, quality)).arrayBuffer())
}

interface TextItem { str: string; transform: number[]; width: number; height: number; fontName: string; hasEOL: boolean }

/** The text of the chosen pages as paragraphs and headings with bold, italic and size. */
export async function extractBlocks(data: Uint8Array, pages: number[], ocr?: (doc: pdfjs.PDFDocumentProxy, index: number) => Promise<string[]>): Promise<DocBlock[]> {
  const doc = await loadPdf(data)
  const blocks: DocBlock[] = []
  try {
    for (const [k, index] of pages.entries()) {
      const page = await doc.getPage(index + 1)
      await page.getOperatorList() // loads the fonts, so their names (Bold, Italic) are known
      const content = await page.getTextContent()
      const style = (fontName: string) => {
        let name = ''
        try { if (page.commonObjs.has(fontName)) name = String((page.commonObjs.get(fontName) as { name?: string })?.name ?? '') } catch { /* unknown font */ }
        return { bold: /bold|black|heavy|semibold|demi/i.test(name), italic: /italic|oblique/i.test(name) }
      }
      const items = (content.items as TextItem[]).filter((i) => typeof i.str === 'string' && i.str.length > 0)
      // A scanned page has no text of its own: read it with OCR when asked.
      if (!items.some((i) => i.str.trim()) && ocr) {
        for (const paragraph of await ocr(doc, index)) blocks.push({ kind: 'paragraph', runs: [{ text: paragraph }] })
        if (k < pages.length - 1) blocks.push({ kind: 'pagebreak' })
        continue
      }
      type Line = { y: number; size: number; runs: DocRun[]; endX: number }
      const lines: Line[] = []
      const sorted = items.map((i) => ({ i, x: i.transform[4], y: i.transform[5], size: Math.hypot(i.transform[2], i.transform[3]) || i.height || 10 }))
        .sort((a, b) => (Math.abs(b.y - a.y) > Math.min(a.size, b.size) * 0.35 ? b.y - a.y : a.x - b.x))
      for (const { i, x, y, size } of sorted) {
        const s = style(i.fontName)
        let line = lines[lines.length - 1]
        if (!line || Math.abs(line.y - y) > Math.min(line.size, size) * 0.35) {
          line = { y, size, runs: [], endX: x }
          lines.push(line)
        }
        let text = i.str
        const last = line.runs[line.runs.length - 1]
        if (last && x - line.endX > size * 0.15 && !last.text.endsWith(' ') && !text.startsWith(' ')) text = ' ' + text
        const rounded = Math.round(size * 2) / 2
        if (last && last.bold === s.bold && last.italic === s.italic && last.size === rounded) last.text += text
        else line.runs.push({ text, bold: s.bold, italic: s.italic, size: rounded })
        line.endX = x + i.width
        line.size = Math.max(line.size, size)
      }
      const sizes = lines.flatMap((l) => l.runs.map((r) => r.size ?? 10)).sort((a, b) => a - b)
      const body = sizes.length ? sizes[Math.floor(sizes.length / 2)] : 10
      let paragraph: Line[] = []
      const flush = () => {
        if (!paragraph.length) return
        const runs: DocRun[] = []
        for (const [n, l] of paragraph.entries()) {
          for (const r of l.runs) {
            const prev = runs[runs.length - 1]
            const text = n > 0 && r === l.runs[0] && prev && !prev.text.endsWith(' ') && !prev.text.endsWith('-') ? ' ' + r.text : r.text
            if (prev && prev.bold === r.bold && prev.italic === r.italic && prev.size === r.size) prev.text += text
            else runs.push({ ...r, text })
          }
        }
        const size = Math.max(...paragraph.map((l) => l.size))
        const length = runs.reduce((n, r) => n + r.text.length, 0)
        const heading = size >= body * 1.35 && length < 200
        blocks.push(heading ? { kind: 'heading', level: size >= body * 1.8 ? 1 : 2, runs } : { kind: 'paragraph', runs })
        paragraph = []
      }
      for (const [n, line] of lines.entries()) {
        const prev = lines[n - 1]
        if (prev && (prev.y - line.y > Math.max(prev.size, line.size) * 1.45 || Math.abs(prev.size - line.size) > Math.max(1.5, body * 0.2))) flush()
        paragraph.push(line)
      }
      flush()
      page.cleanup()
      if (k < pages.length - 1) blocks.push({ kind: 'pagebreak' })
    }
  } finally { void doc.loadingTask.destroy() }
  while (blocks.length && blocks[blocks.length - 1].kind === 'pagebreak') blocks.pop()
  return blocks
}
