// Edit Text: PDFium (build 8149, the same as the Mac app) through the WizLab bridge (PDFiumBridge.c), called with koffi.
// Work happens on temporary copies; the original file is never touched.
import koffi from 'koffi'
import { promises as fs } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'

export interface PickedLine {
  page: number
  text: string
  font: string
  box: [number, number, number, number]
  size: number
  color: [number, number, number]
  group: number[]
  first: number
  /** The document after nested forms were opened up (when the line sat inside a form), else null. */
  exploded: Uint8Array | null
}

type Fn = (...args: unknown[]) => number
let bridge: { pick: Fn; settext: Fn; transform: Fn; explode: Fn } | null = null

export function configurePdfium(options: { pdfium: string; bridge: string }): void {
  const lib = koffi.load(options.bridge)
  const init = lib.func('int wiz_pdf_init(const char*)') as Fn
  if (!init(options.pdfium)) throw new Error('PDFium could not be loaded.')
  bridge = {
    pick: lib.func('int wiz_pdf_pick_line(const char*, int, double, double, _Out_ double*, _Out_ uint16_t*, int, _Out_ char*, int, _Out_ int*, int)') as Fn,
    settext: lib.func('int wiz_pdf_settext_group(const char*, const char*, int, const int*, int, int, const uint16_t*, double, int, int, int, int, int, _Out_ double*)') as Fn,
    transform: lib.func('int wiz_pdf_transform_group(const char*, const char*, int, const int*, int, double, double, double, double, int)') as Fn,
    explode: lib.func('int wiz_pdf_explode(const char*, const char*, int, int, int, int, int, int, _Out_ int*)') as Fn
  }
}

async function withFiles<T>(data: Uint8Array, work: (input: string, output: string) => Promise<T> | T): Promise<T> {
  const dir = join(tmpdir(), `WizLab-Edit-${randomUUID()}`)
  await fs.mkdir(dir, { recursive: true })
  try {
    const input = join(dir, 'in.pdf')
    await fs.writeFile(input, data)
    return await work(input, join(dir, 'out.pdf'))
  } finally { await fs.rm(dir, { recursive: true, force: true }) }
}

const utf16 = (s: string) => { const a = new Uint16Array(s.length + 1); for (let i = 0; i < s.length; i++) a[i] = s.charCodeAt(i); return a }
const fromUtf16 = (a: Uint16Array) => { let s = ''; for (const c of a) { if (!c) break; s += String.fromCharCode(c) } return s }

function pickOnce(file: string, page: number, x: number, y: number) {
  const v = new Float64Array(32), text = new Uint16Array(4096), font = Buffer.alloc(256), group = new Int32Array(4096)
  const ok = bridge!.pick(file, page, x, y, v, text, 4096, font, 256, group, 4096)
  return { ok, v, text: fromUtf16(text), font: font.toString('utf8').replace(/\0.*$/s, ''), group }
}

/** The whole text line under (x, y) in page space, or null when there is no text there. */
export async function pickLine(data: Uint8Array, page: number, x: number, y: number): Promise<PickedLine | null> {
  if (!bridge) throw new Error('Edit Text is not available.')
  return withFiles(data, async (input, output) => {
    let file = input, picked = pickOnce(file, page, x, y), exploded: Uint8Array | null = null
    if (!picked.ok || picked.v[5] !== 1 || picked.v[17]) return null
    const depth = picked.v[0]
    if (depth > 0) {
      // Text inside a form is moved onto the page first (same look and place), then picked again.
      const index = new Int32Array(1)
      if (!bridge!.explode(input, output, page, depth, picked.v[1], picked.v[2], picked.v[3], picked.v[4], index)) return null
      file = output
      exploded = new Uint8Array(await fs.readFile(output))
      picked = pickOnce(file, page, x, y)
      if (!picked.ok || picked.v[5] !== 1 || picked.v[0] !== 0) return null
    }
    const count = Math.max(1, picked.v[31])
    const group = Array.from(picked.group.slice(0, count))
    const v = picked.v
    return {
      page, text: picked.text, font: picked.font, box: [v[6], v[7], v[8], v[9]], size: v[10] || v[11] || 12,
      color: [v[12] / 255, v[13] / 255, v[14] / 255], group, first: v[1], exploded
    }
  })
}

export interface ReplaceOptions {
  /** New font size in points (the PDF's own font is scaled). */
  size?: number
  /** New fill colour, 0–1. */
  color?: [number, number, number]
  /** Remove the line so the interface can write it again in another font (font, bold or italic changed). */
  rewrite?: boolean
}

/** Replaces the line in the PDF's own font, with an optional new size and colour. When the font lacks a typed letter
 *  (or a rewrite is asked for), the old line is removed ("needsText": the interface writes the new text with a
 *  standard font in the same place). "box" is where the new line sits, for underline and strikethrough. */
export async function replaceLine(data: Uint8Array, line: PickedLine, text: string, options: ReplaceOptions = {}): Promise<{ data: Uint8Array; needsText: boolean; box: [number, number, number, number] | null }> {
  if (!bridge) throw new Error('Edit Text is not available.')
  return withFiles(line.exploded ?? data, async (input, output) => {
    const idx = Int32Array.from(line.group), box = new Float64Array(4)
    const factor = options.size && line.size ? options.size / line.size : 1
    const c = options.color?.map((v) => Math.round(Math.max(0, Math.min(1, v)) * 255)) ?? [0, 0, 0]
    const result = text && !options.rewrite
      ? bridge!.settext(input, output, line.page, idx, idx.length, line.first, utf16(text), factor, options.color ? 1 : 0, c[0], c[1], c[2], 255, box) : 3
    if (result === 1) return { data: new Uint8Array(await fs.readFile(output)), needsText: false, box: [box[0], box[1], box[2], box[3]] }
    if (!bridge!.transform(input, output, line.page, idx, idx.length, 0, 0, 1, 0, 1)) throw new Error('This line could not be changed.')
    return { data: new Uint8Array(await fs.readFile(output)), needsText: text.length > 0, box: null }
  })
}
