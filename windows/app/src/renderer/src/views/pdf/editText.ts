// Edit Text: the picked line, what is typed and its Text Styles; applying writes it into the PDF as one undo step.
import { PDFDocument, rgb } from 'pdf-lib'
import { wiz, type PickedLine } from '../../api'
import { applyBytes, pdf } from './model'
import { insertState } from './insertState'
import { addTextBox, type TextFamily } from './insertEngine'

/** "Original" keeps the PDF's own font; the others write the line again in a standard font. */
export type LineFamily = 'Original' | TextFamily
export interface LineStyle { family: LineFamily; size: number; color: [number, number, number]; bold: boolean; italic: boolean; underline: boolean; strike: boolean }

const cleanName = (font: string) => font.replace(/^[A-Z]{6}\+/, '')
export const fontLooksBold = (font: string) => /bold|black|heavy|semibold|demi/i.test(font)
export const fontLooksItalic = (font: string) => /italic|oblique/i.test(font)
/** The standard font closest to the PDF's own one, used when the line has to be written again. */
const nearest = (font: string): TextFamily => /times|serif(?!.*sans)|georgia|garamond|cambria|book/i.test(font) && !/sans/i.test(font) ? 'Times' : /courier|mono|consol/i.test(font) ? 'Courier' : 'Helvetica'

export function startLine(line: NonNullable<ReturnType<typeof insertState.get>['line']>): void {
  const p = line.picked
  insertState.set({
    line, lineText: p.text,
    lineStyle: { family: 'Original', size: Math.round(p.size * 10) / 10, color: p.color, bold: fontLooksBold(p.font), italic: fontLooksItalic(p.font), underline: false, strike: false }
  })
  pdf.set({ status: `Editing a line in ${cleanName(p.font) || 'the PDF font'}. Enter applies, Esc cancels.` })
}

export function cancelLine(): void {
  if (!insertState.get().line) return
  insertState.set({ line: null })
  pdf.set({ status: 'Edit cancelled.' })
}

const same = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 0.5 / 255)

/** Writes the open line into the PDF: its own font when it can (with the new size and colour), else a standard font. */
export function applyLine(): void {
  const { line, lineText: text, lineStyle: st } = insertState.get()
  if (!line) return
  insertState.set({ line: null })
  const p: PickedLine = line.picked
  const sizeChanged = Math.abs(st.size - p.size) > 0.05, colorChanged = !same(st.color, p.color)
  const rewrite = st.family !== 'Original' || st.bold !== fontLooksBold(p.font) || st.italic !== fontLooksItalic(p.font)
  if (text === p.text && !sizeChanged && !colorChanged && !rewrite && !st.underline && !st.strike) { pdf.set({ status: 'No change.' }); return }
  void applyBytes(async (bytes) => {
    const result = await wiz.pdfium.replace(bytes, p, text, { size: sizeChanged ? st.size : undefined, color: colorChanged ? st.color : undefined, rewrite })
    if (!result.needsText && !st.underline && !st.strike) return result.data
    const doc = await PDFDocument.load(result.data, { updateMetadata: false })
    if (result.needsText) {
      // Another font was chosen, or the PDF's font lacks a typed letter: the line is written again in the same place.
      const family = st.family === 'Original' ? nearest(p.font) : st.family
      await addTextBox(doc, p.page, p.box[0], p.box[3] + st.size * 0.05, text, { family, size: st.size, color: st.color, bold: st.bold, italic: st.italic, underline: st.underline, strike: st.strike, align: 0, opacity: 1 })
    } else if (result.box) {
      // Own font kept: underline and strikethrough are drawn along the new line.
      const [l, b, r, t] = result.box, page = doc.getPage(p.page), color = rgb(...st.color), thickness = Math.max(0.6, st.size * 0.06)
      const base = b + (t - b) * 0.18
      if (st.underline) page.drawLine({ start: { x: l, y: base - st.size * 0.12 }, end: { x: r, y: base - st.size * 0.12 }, thickness, color })
      if (st.strike) page.drawLine({ start: { x: l, y: base + st.size * 0.3 }, end: { x: r, y: base + st.size * 0.3 }, thickness, color })
    }
    return doc.save()
  }, 'Text changed. Save to export a copy.')
}
