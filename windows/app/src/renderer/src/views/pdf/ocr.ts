// OCR for scanned pages: Tesseract (WebAssembly) in a Web Worker, offline, English and Malay. All files come with WizLab.
import { createWorker, OEM, type Worker } from 'tesseract.js'
import type { PDFDocumentProxy } from 'pdfjs-dist'
import { canvasBlob, renderToCanvas } from './render'

const asset = (path: string) => new URL(path, document.baseURI).href
let worker: Promise<Worker> | null = null

function ready(): Promise<Worker> {
  if (!worker) {
    worker = createWorker(['eng', 'msa'], OEM.LSTM_ONLY, {
      workerPath: asset('tesseract/worker.min.js'), corePath: asset('tesseract/'), langPath: asset('tessdata/'),
      gzip: true, cacheMethod: 'none', workerBlobURL: false
    })
    worker.catch(() => { worker = null })
  }
  return worker
}

/** Paragraphs read from one page, rendered at about 300 dpi. */
export async function ocrPage(doc: PDFDocumentProxy, index: number): Promise<string[]> {
  const page = await doc.getPage(index + 1)
  const width = page.getViewport({ scale: 300 / 72 }).width
  const canvas = await renderToCanvas(doc, index, Math.min(width, 3400))
  const w = await ready()
  const { data } = await w.recognize(await canvasBlob(canvas), {}, { text: true, blocks: true })
  const paragraphs: string[] = []
  for (const block of data.blocks ?? []) {
    for (const p of block.paragraphs ?? []) {
      const text = p.lines.map((l) => l.text.trim()).filter(Boolean).join(' ').replace(/\s+/g, ' ').trim()
      if (text && p.confidence > 30) paragraphs.push(text)
    }
  }
  return paragraphs
}
