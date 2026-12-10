// PDF compression: photos and scans inside the PDF are re-encoded as JPEG at the chosen quality, scaled to the chosen
// resolution and longest side; text and vector graphics are untouched (like the QuartzFilter used by the Mac app).
import { inflateSync } from 'node:zlib'
import sharp, { type Sharp } from 'sharp'
import { PDFArray, PDFDict, PDFDocument, PDFName, PDFNumber, PDFRawStream, PDFRef } from 'pdf-lib'

export class PdfError extends Error {}

export interface CompressOptions { quality: number; resolution: number; maxSide: number }

/** The Mac presets: Smallest, Balanced, High (Custom keeps the current values). */
export const compressPresets: CompressOptions[] = [
  { quality: 0.5, resolution: 96, maxSide: 1800 },
  { quality: 0.65, resolution: 144, maxSide: 2400 },
  { quality: 0.85, resolution: 300, maxSide: 6000 }
]
export const screenOptions = (screen: boolean): CompressOptions => (screen ? compressPresets[1] : { quality: 0.85, resolution: 300, maxSide: 6000 })

const name = (dict: PDFDict, key: string) => dict.get(PDFName.of(key))
const number = (dict: PDFDict, key: string) => {
  const value = dict.lookup(PDFName.of(key))
  return value instanceof PDFNumber ? value.asNumber() : undefined
}

/** Undoes PNG predictors (Predictor ≥ 10) of a FlateDecode image. */
function unpredict(data: Uint8Array, columns: number, colors: number): Uint8Array | null {
  const stride = columns * colors
  const rows = Math.floor(data.length / (stride + 1))
  const out = new Uint8Array(rows * stride)
  for (let y = 0; y < rows; y++) {
    const filter = data[y * (stride + 1)]
    const row = data.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1))
    const target = out.subarray(y * stride, (y + 1) * stride)
    const above = y > 0 ? out.subarray((y - 1) * stride, y * stride) : new Uint8Array(stride)
    for (let x = 0; x < stride; x++) {
      const a = x >= colors ? target[x - colors] : 0
      const b = above[x]
      const c = x >= colors ? above[x - colors] : 0
      let value: number
      switch (filter) {
        case 0: value = row[x]; break
        case 1: value = row[x] + a; break
        case 2: value = row[x] + b; break
        case 3: value = row[x] + ((a + b) >> 1); break
        case 4: {
          const p = a + b - c, pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c)
          value = row[x] + (pa <= pb && pa <= pc ? a : pb <= pc ? b : c)
          break
        }
        default: return null
      }
      target[x] = value & 255
    }
  }
  return out
}

function channelsOf(doc: PDFDocument, value: unknown): number | null {
  const resolved = value instanceof PDFRef ? doc.context.lookup(value) : value
  if (resolved === PDFName.of('DeviceRGB')) return 3
  if (resolved === PDFName.of('DeviceGray')) return 1
  if (resolved instanceof PDFArray && resolved.size() === 2 && resolved.get(0) === PDFName.of('ICCBased')) {
    const profile = resolved.lookup(1)
    const n = profile instanceof PDFRawStream ? number(profile.dict, 'N') : undefined
    return n === 1 || n === 3 ? n : null
  }
  return null
}

export async function compressPdf(input: Uint8Array, options: CompressOptions): Promise<Uint8Array> {
  let doc: PDFDocument
  try {
    doc = await PDFDocument.load(input, { updateMetadata: false })
  } catch (error) {
    if (String(error).includes('encrypted')) throw new PdfError('Export an unlocked copy before compressing this PDF.')
    throw new PdfError('Cannot read this PDF.')
  }
  const pages = doc.getPageCount()
  if (pages === 0) throw new PdfError('Cannot read this PDF.')
  const largestPage = Math.max(...doc.getPages().map((p) => Math.max(p.getWidth(), p.getHeight()) / 72))
  const cap = Math.max(256, Math.min(Math.max(256, options.maxSide), Math.ceil(largestPage * Math.max(36, options.resolution))))
  const quality = Math.round(Math.max(0.05, Math.min(1, options.quality)) * 100)

  // Masks stay lossless: collect every image used as an /SMask or /Mask.
  const masks = new Set<string>()
  for (const [, object] of doc.context.enumerateIndirectObjects()) {
    if (object instanceof PDFRawStream) {
      for (const key of ['SMask', 'Mask']) {
        const ref = object.dict.get(PDFName.of(key))
        if (ref instanceof PDFRef) masks.add(ref.toString())
      }
    }
  }

  for (const [ref, object] of doc.context.enumerateIndirectObjects()) {
    if (!(object instanceof PDFRawStream) || masks.has(ref.toString())) continue
    const dict = object.dict
    if (name(dict, 'Subtype') !== PDFName.of('Image') || dict.lookup(PDFName.of('ImageMask'))?.toString() === 'true') continue
    if (dict.get(PDFName.of('Decode')) || number(dict, 'BitsPerComponent') !== 8) continue
    if (dict.lookup(PDFName.of('Mask')) instanceof PDFArray) continue // colour-key masks need exact colours
    const width = number(dict, 'Width') ?? 0, height = number(dict, 'Height') ?? 0
    const channels = channelsOf(doc, dict.get(PDFName.of('ColorSpace')))
    if (!width || !height || !channels) continue
    const filter = dict.lookup(PDFName.of('Filter'))
    const filters = filter instanceof PDFArray ? filter.asArray() : filter ? [filter] : []
    if (filters.length !== 1) continue
    let image: Sharp
    try {
      if (filters[0] === PDFName.of('DCTDecode')) {
        image = sharp(Buffer.from(object.contents))
      } else if (filters[0] === PDFName.of('FlateDecode')) {
        let pixels: Uint8Array | null = inflateSync(object.contents)
        const parms = dict.lookup(PDFName.of('DecodeParms'))
        const predictor = parms instanceof PDFDict ? number(parms, 'Predictor') ?? 1 : 1
        if (predictor >= 10) pixels = unpredict(pixels, width, channels)
        else if (predictor !== 1) continue
        if (!pixels || pixels.length < width * height * channels) continue
        image = sharp(Buffer.from(pixels.buffer, pixels.byteOffset, width * height * channels), { raw: { width, height, channels: channels as 1 | 3 } })
      } else continue
      const scale = Math.min(1, cap / Math.max(width, height))
      const w = Math.max(1, Math.round(width * scale)), h = Math.max(1, Math.round(height * scale))
      let pipeline = image.resize(w, h, { fit: 'fill', kernel: 'lanczos3' })
      if (channels === 1) pipeline = pipeline.toColourspace('b-w')
      const encoded = await pipeline.jpeg({ quality, chromaSubsampling: '4:2:0' }).toBuffer()
      if (encoded.length >= object.contents.length) continue
      const next = doc.context.obj({
        Type: 'XObject', Subtype: 'Image', Width: w, Height: h, BitsPerComponent: 8,
        ColorSpace: channels === 1 ? 'DeviceGray' : 'DeviceRGB', Filter: 'DCTDecode', Length: encoded.length
      }) as PDFDict
      for (const key of ['SMask', 'Mask', 'Interpolate', 'Intent']) {
        const value = dict.get(PDFName.of(key))
        if (value) next.set(PDFName.of(key), value)
      }
      doc.context.assign(ref, PDFRawStream.of(next, encoded))
    } catch {
      continue // an image that cannot be decoded stays as it is
    }
  }
  const output = await doc.save({ useObjectStreams: true })
  const check = await PDFDocument.load(output, { updateMetadata: false }).catch(() => null)
  if (!check || check.getPageCount() !== pages) throw new PdfError('Could not create a valid compressed PDF.')
  return output.length < input.length ? output : input
}
