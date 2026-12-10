// Insert: text boxes as real PDF text, pictures and signatures, Palang IC and Redact (PDFEditEngine on the Mac).
import { PDFDocument, StandardFonts, degrees, rgb, type PDFFont } from 'pdf-lib'
import { loadPdf, renderToCanvas, canvasBlob } from './render'

export interface ICStamp { purpose: string; recipient: string; date: string; x: number; y: number; angle: number; size: number; opacity: number; color: [number, number, number] }
export const defaultStamp: ICStamp = { purpose: 'UNTUK KEGUNAAN PERMOHONAN SAHAJA', recipient: '', date: '', x: 0.5, y: 0.5, angle: -25, size: 18, opacity: 0.65, color: [0.9, 0.12, 0.12] }
export const stampText = (s: ICStamp) => [s.purpose, s.recipient, s.date].map((t) => t.trim()).filter(Boolean).join(' · ')

export const textFonts = {
  'Helvetica': [StandardFonts.Helvetica, StandardFonts.HelveticaBold, StandardFonts.HelveticaOblique, StandardFonts.HelveticaBoldOblique],
  'Times': [StandardFonts.TimesRoman, StandardFonts.TimesRomanBold, StandardFonts.TimesRomanItalic, StandardFonts.TimesRomanBoldItalic],
  'Courier': [StandardFonts.Courier, StandardFonts.CourierBold, StandardFonts.CourierOblique, StandardFonts.CourierBoldOblique]
} as const
export type TextFamily = keyof typeof textFonts
export interface TextStyle { family: TextFamily; size: number; bold: boolean; italic: boolean; underline: boolean; strike: boolean; align: 0 | 1 | 2; color: [number, number, number]; opacity: number }
export const defaultTextStyle: TextStyle = { family: 'Helvetica', size: 14, bold: false, italic: false, underline: false, strike: false, align: 0, color: [0, 0, 0], opacity: 1 }

/** The standard PDF fonts cover Western European letters (Malay and English); others are replaced. */
function safe(font: PDFFont, text: string): string {
  return [...text].map((ch) => { try { font.encodeText(ch); return ch } catch { return '?' } }).join('')
}

/** Real, searchable PDF text; (x, y) is the top-left of the box in PDF space. */
export async function addTextBox(doc: PDFDocument, page: number, x: number, y: number, text: string, s: TextStyle): Promise<void> {
  const font = await doc.embedFont(textFonts[s.family][(s.bold ? 1 : 0) + (s.italic ? 2 : 0)])
  const p = doc.getPage(page)
  const lines = text.split(/\r?\n/).map((l) => safe(font, l))
  const width = Math.max(...lines.map((l) => font.widthOfTextAtSize(l, s.size)))
  const color = rgb(...s.color)
  lines.forEach((line, i) => {
    const w = font.widthOfTextAtSize(line, s.size)
    const lx = x + (s.align === 1 ? (width - w) / 2 : s.align === 2 ? width - w : 0)
    const ly = y - s.size * 0.95 - i * s.size * 1.2
    p.drawText(line, { x: lx, y: ly, size: s.size, font, color, opacity: s.opacity })
    const t = Math.max(0.6, s.size * 0.06)
    if (s.underline && w) p.drawLine({ start: { x: lx, y: ly - s.size * 0.12 }, end: { x: lx + w, y: ly - s.size * 0.12 }, thickness: t, color, opacity: s.opacity })
    if (s.strike && w) p.drawLine({ start: { x: lx, y: ly + s.size * 0.3 }, end: { x: lx + w, y: ly + s.size * 0.3 }, thickness: t, color, opacity: s.opacity })
  })
}

export async function addPicture(doc: PDFDocument, page: number, image: { data: Uint8Array; kind: 'jpg' | 'png'; width: number; height: number }, cx: number, cy: number): Promise<void> {
  const p = doc.getPage(page)
  const embedded = image.kind === 'jpg' ? await doc.embedJpg(image.data) : await doc.embedPng(image.data)
  const maxW = p.getWidth() * 0.4, scale = Math.min(1, maxW / image.width, (p.getHeight() * 0.4) / image.height)
  const w = image.width * scale, h = image.height * scale
  p.drawImage(embedded, { x: cx - w / 2, y: cy - h / 2, width: w, height: h })
}

/** Palang IC: the purpose line between two rules, rotated across the page, on the chosen pages. */
export async function stampPalangIC(doc: PDFDocument, pages: number[], s: ICStamp): Promise<void> {
  const font = await doc.embedFont(StandardFonts.HelveticaBold)
  const text = safe(font, stampText(s))
  if (!text) throw new Error('Type the purpose of the copy first.')
  const color = rgb(...s.color), a = (s.angle * Math.PI) / 180
  const at = (cx: number, cy: number, lx: number, ly: number) => ({ x: cx + lx * Math.cos(a) - ly * Math.sin(a), y: cy + lx * Math.sin(a) + ly * Math.cos(a) })
  for (const i of pages) {
    const p = doc.getPage(i)
    const { width: W, height: H } = p.getSize()
    const cx = W * s.x, cy = H * s.y, half = (W * 0.78) / 2
    for (const ly of [-s.size * 1.1, s.size * 1.6]) p.drawLine({ start: at(cx, cy, -half, ly), end: at(cx, cy, half, ly), thickness: 2, color, opacity: s.opacity })
    let size = s.size
    while (font.widthOfTextAtSize(text, size) > half * 2 && size > 6) size -= 0.5
    const tw = font.widthOfTextAtSize(text, size)
    p.drawText(text, { ...at(cx, cy, -tw / 2, -size * 0.1), size, font, color, opacity: s.opacity, rotate: degrees(s.angle) })
  }
}

/** Redact: black boxes over the chosen areas, then every page becomes a picture so no text is left underneath. */
export async function redactDocument(bytes: Uint8Array, areas: { page: number; quads: number[] }[]): Promise<Uint8Array> {
  const source = await loadPdf(bytes)
  const out = await PDFDocument.create()
  try {
    for (let i = 0; i < source.numPages; i++) {
      const page = await source.getPage(i + 1)
      const v1 = page.getViewport({ scale: 1 })
      const scale = Math.min(3, Math.max(2, 2400 / Math.max(v1.width, v1.height)))
      const canvas = await renderToCanvas(source, i, v1.width * scale)
      const view = page.getViewport({ scale: canvas.width / v1.width })
      const ctx = canvas.getContext('2d')!
      ctx.fillStyle = '#000'
      for (const area of areas.filter((a) => a.page === i)) {
        for (let q = 0; q + 7 < area.quads.length; q += 8) {
          const pts = [0, 2, 4, 6].map((k) => view.convertToViewportPoint(area.quads[q + k], area.quads[q + k + 1]))
          const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1])
          ctx.fillRect(Math.min(...xs) - 2, Math.min(...ys) - 2, Math.max(...xs) - Math.min(...xs) + 4, Math.max(...ys) - Math.min(...ys) + 4)
        }
      }
      const jpg = await out.embedJpg(new Uint8Array(await (await canvasBlob(canvas, 'image/jpeg', 0.9)).arrayBuffer()))
      out.addPage([v1.width, v1.height]).drawImage(jpg, { x: 0, y: 0, width: v1.width, height: v1.height })
    }
  } finally { void source.loadingTask.destroy() }
  return out.save()
}
