// PDF annotations for Annotate: read, add, restyle, move and delete marks with pdf-lib.
// Every mark gets its own appearance stream, so it looks the same in WizLab, Edge, Acrobat and on paper.
import { PDFArray, PDFDict, PDFDocument, PDFHexString, PDFName, PDFNumber, PDFRef, PDFString } from 'pdf-lib'

export type MarkType = 'Highlight' | 'Underline' | 'StrikeOut' | 'Text' | 'Square' | 'Circle' | 'Line' | 'Ink'
export const markTypes: MarkType[] = ['Highlight', 'Underline', 'StrikeOut', 'Text', 'Square', 'Circle', 'Line', 'Ink']
export type RGB = [number, number, number]

export interface Mark {
  id: string
  page: number
  index: number
  type: MarkType
  rect: [number, number, number, number]
  color: RGB
  opacity: number
  width: number
  contents: string
  quads?: number[]
  ink?: number[][]
  line?: number[]
}

export const isTextMark = (type?: string) => type === 'Highlight' || type === 'Underline' || type === 'StrikeOut'
export const markKind = (type?: string) => ({ Highlight: 'Highlight', Underline: 'Underline', StrikeOut: 'Strikethrough', Text: 'Comment', Square: 'Rectangle', Circle: 'Ellipse', Line: 'Arrow', Ink: 'Drawing' } as Record<string, string>)[type ?? ''] ?? 'Annotation'

const n = (v: number) => (Math.round(v * 100) / 100).toString()
const nums = (a: PDFArray | undefined) => (a ? a.asArray().map((x) => (x instanceof PDFNumber ? x.asNumber() : 0)) : [])

function annotsOf(doc: PDFDocument, page: number): PDFArray | undefined {
  return doc.getPage(page).node.lookupMaybe(PDFName.of('Annots'), PDFArray)
}

function colorOf(dict: PDFDict): RGB {
  const c = nums(dict.lookupMaybe(PDFName.of('C'), PDFArray))
  if (c.length === 3) return [c[0], c[1], c[2]]
  if (c.length === 1) return [c[0], c[0], c[0]]
  if (c.length === 4) return [(1 - c[0]) * (1 - c[3]), (1 - c[1]) * (1 - c[3]), (1 - c[2]) * (1 - c[3])]
  return [1, 0.85, 0.2]
}

function widthOf(dict: PDFDict): number {
  const bs = dict.lookupMaybe(PDFName.of('BS'), PDFDict)
  const w = bs?.lookupMaybe(PDFName.of('W'), PDFNumber)?.asNumber()
  if (w !== undefined) return w
  const border = nums(dict.lookupMaybe(PDFName.of('Border'), PDFArray))
  return border.length >= 3 ? border[2] : 1
}

export function readMarks(doc: PDFDocument): Mark[] {
  const marks: Mark[] = []
  for (let page = 0; page < doc.getPageCount(); page++) {
    const annots = annotsOf(doc, page)
    if (!annots) continue
    annots.asArray().forEach((entry, index) => {
      const dict = entry instanceof PDFRef ? doc.context.lookup(entry) : entry
      if (!(dict instanceof PDFDict)) return
      const type = dict.lookupMaybe(PDFName.of('Subtype'), PDFName)?.decodeText() as MarkType | undefined
      if (!type || !markTypes.includes(type)) return
      const rect = nums(dict.lookupMaybe(PDFName.of('Rect'), PDFArray))
      if (rect.length !== 4) return
      const contents = dict.lookupMaybe(PDFName.of('Contents'), PDFString, PDFHexString)?.decodeText() ?? ''
      const ink = dict.lookupMaybe(PDFName.of('InkList'), PDFArray)?.asArray().map((s) => nums(s instanceof PDFArray ? s : undefined))
      marks.push({
        id: `${page}:${entry instanceof PDFRef ? entry.toString() : `#${index}`}`, page, index, type,
        rect: [Math.min(rect[0], rect[2]), Math.min(rect[1], rect[3]), Math.max(rect[0], rect[2]), Math.max(rect[1], rect[3])],
        color: colorOf(dict), opacity: dict.lookupMaybe(PDFName.of('CA'), PDFNumber)?.asNumber() ?? 1, width: widthOf(dict), contents,
        quads: dict.has(PDFName.of('QuadPoints')) ? nums(dict.lookupMaybe(PDFName.of('QuadPoints'), PDFArray)) : undefined,
        ink, line: dict.has(PDFName.of('L')) ? nums(dict.lookupMaybe(PDFName.of('L'), PDFArray)) : undefined
      })
    })
  }
  return marks
}

/** Drawing commands of a mark's appearance, in page space. */
function appearanceOps(m: Omit<Mark, 'id' | 'index' | 'page'>): string {
  const [r, g, b] = m.color.map(n)
  const ops: string[] = []
  const w = Math.max(0.25, m.width)
  const quads = m.quads ?? []
  const boxes: [number, number, number, number][] = []
  for (let i = 0; i + 7 < quads.length; i += 8) {
    const xs = [quads[i], quads[i + 2], quads[i + 4], quads[i + 6]], ys = [quads[i + 1], quads[i + 3], quads[i + 5], quads[i + 7]]
    boxes.push([Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)])
  }
  switch (m.type) {
    case 'Highlight':
      ops.push(`${r} ${g} ${b} rg`)
      for (const [x1, y1, x2, y2] of boxes) ops.push(`${n(x1)} ${n(y1)} ${n(x2 - x1)} ${n(y2 - y1)} re f`)
      break
    case 'Underline':
    case 'StrikeOut':
      ops.push(`${r} ${g} ${b} RG`)
      for (const [x1, y1, x2, y2] of boxes) {
        const h = y2 - y1, y = m.type === 'Underline' ? y1 + h * 0.1 : y1 + h * 0.42
        ops.push(`${n(Math.max(0.6, h * 0.07))} w ${n(x1)} ${n(y)} m ${n(x2)} ${n(y)} l S`)
      }
      break
    case 'Square': {
      const [x1, y1, x2, y2] = m.rect
      ops.push(`${r} ${g} ${b} RG ${n(w)} w ${n(x1 + w / 2)} ${n(y1 + w / 2)} ${n(Math.max(0, x2 - x1 - w))} ${n(Math.max(0, y2 - y1 - w))} re S`)
      break
    }
    case 'Circle': {
      const [x1, y1, x2, y2] = m.rect
      const cx = (x1 + x2) / 2, cy = (y1 + y2) / 2, rx = Math.max(0, (x2 - x1 - w) / 2), ry = Math.max(0, (y2 - y1 - w) / 2), k = 0.5523
      ops.push(`${r} ${g} ${b} RG ${n(w)} w ${n(cx + rx)} ${n(cy)} m`,
        `${n(cx + rx)} ${n(cy + ry * k)} ${n(cx + rx * k)} ${n(cy + ry)} ${n(cx)} ${n(cy + ry)} c`,
        `${n(cx - rx * k)} ${n(cy + ry)} ${n(cx - rx)} ${n(cy + ry * k)} ${n(cx - rx)} ${n(cy)} c`,
        `${n(cx - rx)} ${n(cy - ry * k)} ${n(cx - rx * k)} ${n(cy - ry)} ${n(cx)} ${n(cy - ry)} c`,
        `${n(cx + rx * k)} ${n(cy - ry)} ${n(cx + rx)} ${n(cy - ry * k)} ${n(cx + rx)} ${n(cy)} c S`)
      break
    }
    case 'Line': {
      const [x1, y1, x2, y2] = m.line ?? [m.rect[0], m.rect[1], m.rect[2], m.rect[3]]
      const angle = Math.atan2(y2 - y1, x2 - x1), head = Math.max(8, w * 4), spread = (28 * Math.PI) / 180
      const a = [x2 - head * Math.cos(angle - spread), y2 - head * Math.sin(angle - spread)], c = [x2 - head * Math.cos(angle + spread), y2 - head * Math.sin(angle + spread)]
      ops.push(`${r} ${g} ${b} RG ${n(w)} w 1 J 1 j ${n(x1)} ${n(y1)} m ${n(x2)} ${n(y2)} l S`,
        `${n(a[0])} ${n(a[1])} m ${n(x2)} ${n(y2)} l ${n(c[0])} ${n(c[1])} l S`)
      break
    }
    case 'Ink':
      ops.push(`${r} ${g} ${b} RG ${n(w)} w 1 J 1 j`)
      for (const stroke of m.ink ?? []) {
        if (stroke.length < 2) continue
        ops.push(`${n(stroke[0])} ${n(stroke[1])} m` + (stroke.length === 2 ? ` ${n(stroke[0] + 0.01)} ${n(stroke[1])} l` : ''))
        for (let i = 2; i + 1 < stroke.length; i += 2) ops.push(`${n(stroke[i])} ${n(stroke[i + 1])} l`)
        ops.push('S')
      }
      break
    case 'Text': {
      const [x1, y1, x2, y2] = m.rect
      const s = Math.min(x2 - x1, y2 - y1), x = x1, y = y1 + (y2 - y1 - s)
      const p = (fx: number, fy: number) => `${n(x + fx * s)} ${n(y + fy * s)}`
      ops.push(`${r} ${g} ${b} rg 0.25 0.25 0.25 RG 0.8 w`,
        `${p(0.12, 0.92)} m ${p(0.88, 0.92)} l ${p(0.88, 0.36)} l ${p(0.46, 0.36)} l ${p(0.24, 0.12)} l ${p(0.28, 0.36)} l ${p(0.12, 0.36)} l h B`,
        `1 1 1 RG 1.2 w ${p(0.24, 0.76)} m ${p(0.76, 0.76)} l S ${p(0.24, 0.62)} m ${p(0.76, 0.62)} l S ${p(0.24, 0.48)} m ${p(0.6, 0.48)} l S`)
      break
    }
  }
  return ops.join('\n')
}

function boundsOf(m: Omit<Mark, 'id' | 'index' | 'page'>): [number, number, number, number] {
  const pad = Math.max(1, m.width)
  let xs: number[] = [], ys: number[] = []
  if (m.quads?.length) for (let i = 0; i + 1 < m.quads.length; i += 2) { xs.push(m.quads[i]); ys.push(m.quads[i + 1]) }
  else if (m.ink?.length) for (const s of m.ink) for (let i = 0; i + 1 < s.length; i += 2) { xs.push(s[i]); ys.push(s[i + 1]) }
  else if (m.line) { xs = [m.line[0], m.line[2]]; ys = [m.line[1], m.line[3]] }
  else return m.rect
  const extra = m.type === 'Line' ? Math.max(8, m.width * 4) + pad : m.type === 'Ink' ? pad : 0
  return [Math.min(...xs) - extra, Math.min(...ys) - extra, Math.max(...xs) + extra, Math.max(...ys) + extra]
}

function writeMark(doc: PDFDocument, dict: PDFDict, m: Omit<Mark, 'id' | 'index' | 'page'>): void {
  const rect = boundsOf(m)
  const ctx = doc.context
  dict.set(PDFName.of('Type'), PDFName.of('Annot'))
  dict.set(PDFName.of('Subtype'), PDFName.of(m.type))
  dict.set(PDFName.of('Rect'), ctx.obj(rect.map((v) => Math.round(v * 100) / 100)))
  dict.set(PDFName.of('C'), ctx.obj(m.color.map((v) => Math.round(v * 1000) / 1000)))
  dict.set(PDFName.of('CA'), PDFNumber.of(m.opacity))
  dict.set(PDFName.of('F'), PDFNumber.of(4))
  dict.set(PDFName.of('M'), PDFString.fromDate(new Date()))
  dict.set(PDFName.of('Contents'), PDFHexString.fromText(m.contents))
  if (!dict.has(PDFName.of('T'))) dict.set(PDFName.of('T'), PDFHexString.fromText('WizLab'))
  if (['Square', 'Circle', 'Line', 'Ink'].includes(m.type)) dict.set(PDFName.of('BS'), ctx.obj({ Type: 'Border', W: m.width, S: 'S' }))
  if (m.quads) dict.set(PDFName.of('QuadPoints'), ctx.obj(m.quads.map((v) => Math.round(v * 100) / 100)))
  if (m.ink) dict.set(PDFName.of('InkList'), ctx.obj(m.ink.map((s) => s.map((v) => Math.round(v * 100) / 100))))
  if (m.line) { dict.set(PDFName.of('L'), ctx.obj(m.line.map((v) => Math.round(v * 100) / 100))); dict.set(PDFName.of('LE'), ctx.obj(['None', 'OpenArrow'])) }
  if (m.type === 'Text') dict.set(PDFName.of('Name'), PDFName.of('Comment'))
  const gs = m.type === 'Highlight' ? { Type: 'ExtGState', CA: m.opacity, ca: m.opacity, BM: 'Multiply' } : { Type: 'ExtGState', CA: m.opacity, ca: m.opacity }
  const stream = ctx.stream(`/G0 gs\n${appearanceOps(m)}`, { Type: 'XObject', Subtype: 'Form', BBox: rect, Resources: { ExtGState: { G0: gs } } })
  dict.set(PDFName.of('AP'), ctx.obj({ N: ctx.register(stream) }))
}

/** Adds a mark and returns its id (page:object reference), which stays the same after saving. */
export function addMark(doc: PDFDocument, page: number, mark: Omit<Mark, 'id' | 'index' | 'page' | 'rect'> & { rect?: Mark['rect'] }): string {
  const dict = doc.context.obj({}) as PDFDict
  writeMark(doc, dict, { ...mark, rect: mark.rect ?? [0, 0, 0, 0] })
  const ref = doc.context.register(dict)
  doc.getPage(page).node.addAnnot(ref)
  return `${page}:${ref.toString()}`
}

function locate(doc: PDFDocument, id: string): { annots: PDFArray; index: number; dict: PDFDict } | null {
  const [pageText, key] = id.split(':')
  const page = Number(pageText)
  if (!Number.isInteger(page) || page < 0 || page >= doc.getPageCount()) return null
  const annots = annotsOf(doc, page)
  if (!annots) return null
  const entries = annots.asArray()
  const index = key.startsWith('#') ? Number(key.slice(1)) : entries.findIndex((e) => e instanceof PDFRef && e.toString() === key)
  const entry = entries[index]
  const dict = entry instanceof PDFRef ? doc.context.lookup(entry) : entry
  return dict instanceof PDFDict ? { annots, index, dict } : null
}

export function updateMark(doc: PDFDocument, mark: Mark, patch: Partial<Pick<Mark, 'color' | 'opacity' | 'width' | 'contents'>> & { dx?: number; dy?: number }): void {
  const found = locate(doc, mark.id)
  if (!found) throw new Error('This mark was not found on its page.')
  const next = { ...mark, ...patch }
  const dx = patch.dx ?? 0, dy = patch.dy ?? 0
  if ((dx || dy) && !isTextMark(mark.type)) {
    next.rect = [mark.rect[0] + dx, mark.rect[1] + dy, mark.rect[2] + dx, mark.rect[3] + dy]
    if (mark.ink) next.ink = mark.ink.map((s) => s.map((v, i) => v + (i % 2 ? dy : dx)))
    if (mark.line) next.line = mark.line.map((v, i) => v + (i % 2 ? dy : dx))
  }
  writeMark(doc, found.dict, next)
}

export function deleteMark(doc: PDFDocument, mark: Mark): void {
  const found = locate(doc, mark.id)
  if (!found) return
  const popup = found.dict.get(PDFName.of('Popup'))
  found.annots.remove(found.index)
  if (popup instanceof PDFRef) {
    const i = found.annots.asArray().findIndex((e) => e instanceof PDFRef && e.toString() === popup.toString())
    if (i >= 0) found.annots.remove(i)
  }
}
