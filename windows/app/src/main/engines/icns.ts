// Apple icon files (.icns): read the largest picture inside, and write a full Mac icon set from any image.
// An .icns file is "icns" + length, then entries of type (4 letters) + length + data. Modern entries hold PNG or
// JPEG 2000; old ones hold 24-bit pictures packed with run lengths plus a separate 8-bit mask.
import sharp, { type Sharp } from 'sharp'

export interface IcnsPicture { kind: 'png' | 'jp2' | 'rgba'; size: number; data: Buffer }

// Old packed pictures and their masks, by side length.
const PACKED: Record<string, { size: number; mask: string }> = {
  is32: { size: 16, mask: 's8mk' }, il32: { size: 32, mask: 'l8mk' }, ih32: { size: 48, mask: 'h8mk' }, it32: { size: 128, mask: 't8mk' }
}
// ARGB pictures (packed the same way, alpha first) used by ic04 / ic05 / icsb.
const ARGB: Record<string, number> = { ic04: 16, ic05: 32, icsb: 18 }
// Side length of the PNG / JPEG 2000 entries (for choosing the largest before decoding).
const MODERN: Record<string, number> = {
  icp4: 16, icp5: 32, icp6: 64, ic07: 128, ic08: 256, ic09: 512, ic10: 1024, ic11: 32, ic12: 64, ic13: 256, ic14: 512, icsB: 36, sb24: 24, SB24: 48
}

const isPng = (b: Buffer) => b.length > 8 && b.readUInt32BE(0) === 0x89504e47
const isJp2 = (b: Buffer) => b.length > 12 && ((b.readUInt32BE(0) === 0x0c && b.readUInt32BE(4) === 0x6a502020) || b.readUInt32BE(0) === 0xff4fff51)

function entries(file: Buffer): Map<string, Buffer> {
  if (file.length < 8 || file.toString('latin1', 0, 4) !== 'icns') throw new Error('This is not an Apple icon (.icns) file.')
  const end = Math.min(file.length, file.readUInt32BE(4) || file.length)
  const map = new Map<string, Buffer>()
  for (let at = 8; at + 8 <= end;) {
    const type = file.toString('latin1', at, at + 4), length = file.readUInt32BE(at + 4)
    if (length < 8 || at + length > end) break
    if (!map.has(type)) map.set(type, file.subarray(at + 8, at + length))
    at += length
  }
  return map
}

/** Unpacks `channels` planes of `pixels` bytes each (Apple's run-length packing). */
function unpack(data: Buffer, pixels: number, channels: number): Buffer | null {
  const out = Buffer.alloc(pixels * channels)
  let i = 0, o = 0
  while (o < out.length && i < data.length) {
    const b = data[i++]
    if (b < 0x80) { const n = b + 1; if (i + n > data.length) return null; data.copy(out, o, i, i + n); i += n; o += n }
    else { const n = b - 125; if (i >= data.length) return null; out.fill(data[i++], o, Math.min(out.length, o + n)); o += n }
  }
  return o >= out.length ? out : null
}

/** Every picture in the file, largest first. */
export function icnsPictures(file: Buffer): IcnsPicture[] {
  const map = entries(file), found: IcnsPicture[] = []
  for (const [type, data] of map) {
    if (isPng(data)) found.push({ kind: 'png', size: MODERN[type] ?? 0, data })
    else if (isJp2(data)) found.push({ kind: 'jp2', size: MODERN[type] ?? 0, data })
    else if (ARGB[type] && data.toString('latin1', 0, 4) === 'ARGB') {
      const s = ARGB[type], planes = unpack(data.subarray(4), s * s, 4)
      if (!planes) continue
      const rgba = Buffer.alloc(s * s * 4)
      for (let p = 0; p < s * s; p++) { rgba[p * 4] = planes[s * s + p]; rgba[p * 4 + 1] = planes[2 * s * s + p]; rgba[p * 4 + 2] = planes[3 * s * s + p]; rgba[p * 4 + 3] = planes[p] }
      found.push({ kind: 'rgba', size: s, data: rgba })
    } else if (PACKED[type]) {
      const { size: s, mask } = PACKED[type]
      const body = type === 'it32' ? data.subarray(4) : data
      // Tiny old icons may be stored raw (3 bytes per pixel) instead of packed.
      const planes = body.length === s * s * 4 ? null : unpack(body, s * s, 3)
      const alpha = map.get(mask)
      const rgba = Buffer.alloc(s * s * 4)
      for (let p = 0; p < s * s; p++) {
        if (planes) { rgba[p * 4] = planes[p]; rgba[p * 4 + 1] = planes[s * s + p]; rgba[p * 4 + 2] = planes[2 * s * s + p] }
        else { rgba[p * 4] = body[p * 4 + 1]; rgba[p * 4 + 1] = body[p * 4 + 2]; rgba[p * 4 + 2] = body[p * 4 + 3] }
        rgba[p * 4 + 3] = alpha && alpha.length >= s * s ? alpha[p] : 255
      }
      if (planes || body.length === s * s * 4) found.push({ kind: 'rgba', size: s, data: rgba })
    }
  }
  return found.sort((a, b) => b.size - a.size)
}

/** The largest picture as PNG; JPEG 2000 entries are decoded by `jp2ToPng` (ImageMagick). */
export async function icnsToPng(file: Buffer, jp2ToPng: (data: Buffer) => Promise<Buffer>): Promise<Buffer> {
  const pictures = icnsPictures(file)
  for (const p of pictures) {
    try {
      if (p.kind === 'png') { await sharp(p.data).metadata(); return p.data }
      if (p.kind === 'jp2') return await jp2ToPng(p.data)
      return await sharp(p.data, { raw: { width: p.size, height: p.size, channels: 4 } }).png().toBuffer()
    } catch { /* try the next picture */ }
  }
  throw new Error('This icon file has no picture that can be read.')
}

// The entries macOS uses for a full icon (iconutil writes the same set): PNG at every size.
const WRITE: [string, number][] = [
  ['icp4', 16], ['icp5', 32], ['icp6', 64], ['ic07', 128], ['ic08', 256], ['ic09', 512], ['ic10', 1024],
  ['ic11', 32], ['ic12', 64], ['ic13', 256], ['ic14', 512]
]

/** A Mac icon (.icns) from any picture: centred on a transparent square, at every size from 16 to 1024 pixels. */
export async function toIcns(image: Sharp): Promise<Buffer> {
  const master = await image.clone().ensureAlpha()
    .resize(1024, 1024, { fit: 'contain', background: { r: 0, g: 0, b: 0, alpha: 0 } }).png().toBuffer()
  const parts: Buffer[] = []
  for (const [type, size] of WRITE) {
    const png = size === 1024 ? master : await sharp(master).resize(size, size, { kernel: 'lanczos3' }).png({ compressionLevel: 9 }).toBuffer()
    const head = Buffer.alloc(8)
    head.write(type, 0, 'latin1'); head.writeUInt32BE(png.length + 8, 4)
    parts.push(head, png)
  }
  const body = Buffer.concat(parts), head = Buffer.alloc(8)
  head.write('icns', 0, 'latin1'); head.writeUInt32BE(body.length + 8, 4)
  return Buffer.concat([head, body])
}
