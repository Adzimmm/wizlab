// Image engine: sharp for common formats, ImageMagick (WebAssembly) for HEIC, camera RAW, BMP, ICO, PSD, TGA and JPEG 2000.
// Mirrors ConverterEngine, CompressionEngine.image and the Image Splitter export of the Mac app.
import { promises as fs, readFileSync } from 'node:fs'
import { extname, join } from 'node:path'
import sharp, { type Metadata, type Sharp } from 'sharp'
import { ImageMagick, MagickFormat, initializeImageMagick } from '@imagemagick/magick-wasm'
import type { SlicePlan } from '../../shared/slices'
import { icnsToPng, toIcns } from './icns'

sharp.cache(false) // never keep user files open (Windows locks open files)

export const MAX_PIXELS = 100_000_000

const SHARP_INPUT = ['jpg', 'jpeg', 'jpe', 'jfif', 'png', 'webp', 'tif', 'tiff', 'gif', 'svg', 'avif']
const MAGICK_INPUT: Record<string, MagickFormat | undefined> = {
  heic: MagickFormat.Heic, heif: MagickFormat.Heif, bmp: MagickFormat.Bmp, dib: MagickFormat.Bmp, ico: MagickFormat.Ico,
  psd: MagickFormat.Psd, tga: MagickFormat.Tga, jp2: MagickFormat.Jp2, j2k: MagickFormat.J2k,
  cr2: MagickFormat.Cr2, cr3: MagickFormat.Cr3, nef: MagickFormat.Nef, nrw: MagickFormat.Nrw, arw: MagickFormat.Arw,
  dng: MagickFormat.Dng, raf: MagickFormat.Raf, orf: MagickFormat.Orf, rw2: MagickFormat.Rw2, pef: MagickFormat.Pef,
  srw: MagickFormat.Srw, x3f: MagickFormat.X3f, erf: MagickFormat.Erf, kdc: MagickFormat.Kdc, dcr: MagickFormat.Dcr,
  mrw: MagickFormat.Mrw, '3fr': MagickFormat.ThreeFr, raw: MagickFormat.Raw, rwl: MagickFormat.Rwl, iiq: MagickFormat.Iiq
}
export const readableImageExtensions = [...SHARP_INPUT, ...Object.keys(MAGICK_INPUT), 'icns']
export const rawExtensions = ['cr2', 'cr3', 'nef', 'nrw', 'arw', 'dng', 'raf', 'orf', 'rw2', 'pef', 'srw', 'x3f', 'erf', 'kdc', 'dcr', 'mrw', '3fr', 'raw', 'rwl', 'iiq']

/** Output formats of the Image Converter (HEIC is replaced by AVIF on Windows). */
export const converterFormats = ['PNG', 'JPEG', 'AVIF', 'TIFF', 'BMP', 'GIF', 'JPEG 2000', 'WebP', 'ICNS'] as const
export type ConverterFormat = (typeof converterFormats)[number]

export class ImageError extends Error {}
const fail = (message: string): never => { throw new ImageError(message) }

let magickWasm: string | undefined
let magickReady: Promise<void> | undefined
/** The main process passes the path of magick.wasm (inside app.asar when packaged). */
export function configureImages(options: { magickWasm: string }): void { magickWasm = options.magickWasm }
function magick(): Promise<void> {
  if (!magickReady) {
    if (!magickWasm) fail('The image decoder is not configured.')
    magickReady = initializeImageMagick(readFileSync(magickWasm!))
  }
  return magickReady
}

const ext = (path: string) => extname(path).slice(1).toLowerCase()

async function magickConvert(bytes: Uint8Array, from: MagickFormat | undefined, to: MagickFormat, quality?: number): Promise<Buffer> {
  await magick()
  return await new Promise<Buffer>((resolve, reject) => {
    const work = (image: { autoOrient(): void; quality: number; write(format: MagickFormat, func: (data: Uint8Array) => void): void }) => {
      try {
        image.autoOrient()
        if (quality !== undefined) image.quality = Math.round(quality * 100)
        image.write(to, (data) => resolve(Buffer.from(data)))
      } catch (error) { reject(error) }
    }
    try {
      if (from !== undefined) ImageMagick.read(bytes, from, work as never)
      else ImageMagick.read(bytes, work as never)
    } catch (error) { reject(error) }
  })
}

/** Decodes any supported still image into a sharp pipeline, upright (EXIF orientation applied). */
export async function open(path: string): Promise<Sharp> {
  const kind = ext(path)
  if (kind === 'svg') return sharp(path, { density: 72, limitInputPixels: MAX_PIXELS })
  if (SHARP_INPUT.includes(kind)) {
    let meta: Metadata
    try { meta = await sharp(path, { limitInputPixels: false }).metadata() } catch { return fail('This image could not be read. It may be damaged or in an unsupported format.') }
    if ((meta.pages ?? 1) > 1) fail('Export individual frames or pages first. Animated or multi-page files are skipped to avoid losing content.')
    if (!meta.width || !meta.height) fail('Image dimensions could not be read.')
    if (meta.width! * meta.height! > MAX_PIXELS) fail('Choose an image up to 100 megapixels.')
    return sharp(path, { limitInputPixels: MAX_PIXELS }).rotate()
  }
  if (kind === 'icns') {
    // Mac icon: the largest picture inside (PNG, JPEG 2000 or the old packed kind).
    let png: Buffer
    try { png = await icnsToPng(await fs.readFile(path), (jp2) => magickConvert(jp2, MagickFormat.Jp2, MagickFormat.Png)) } catch (error) {
      return fail(error instanceof Error && /not an Apple icon|no picture/.test(error.message) ? error.message : 'This icon file could not be decoded. It may be damaged.')
    }
    return sharp(png, { limitInputPixels: MAX_PIXELS })
  }
  if (kind in MAGICK_INPUT) {
    let png: Buffer
    try { png = await magickConvert(await fs.readFile(path), MAGICK_INPUT[kind], MagickFormat.Png) } catch {
      return fail(rawExtensions.includes(kind) ? 'This camera RAW file could not be decoded.' : 'This image could not be decoded. It may be damaged.')
    }
    const meta = await sharp(png).metadata()
    if ((meta.width ?? 0) * (meta.height ?? 0) > MAX_PIXELS) fail('Choose an image up to 100 megapixels.')
    return sharp(png, { limitInputPixels: MAX_PIXELS })
  }
  return fail('This file type is not supported.')
}

/** Like ConverterEngine.decode: an optional longest edge (0 keeps the original size). */
export async function decode(path: string, edge: number): Promise<Sharp> {
  const image = await open(path)
  return edge > 0 ? image.resize(edge, edge, { fit: 'inside', withoutEnlargement: true }) : image
}

async function hasAlpha(image: Sharp): Promise<boolean> {
  const { info, data } = await image.clone().ensureAlpha().extractChannel(3).raw().toBuffer({ resolveWithObject: true })
  void info
  for (let i = 0; i < data.length; i++) if (data[i] !== 255) return true
  return false
}

export async function encode(image: Sharp, format: ConverterFormat, quality: number): Promise<{ data: Buffer; ext: string }> {
  const q = Math.max(1, Math.min(100, Math.round(quality * 100)))
  switch (format) {
    case 'JPEG': return { data: await image.flatten({ background: '#ffffff' }).jpeg({ quality: q }).toBuffer(), ext: 'jpg' }
    case 'PNG': return { data: await image.png().toBuffer(), ext: 'png' }
    case 'WebP': return { data: await image.webp({ quality: q }).toBuffer(), ext: 'webp' }
    case 'TIFF': return { data: await image.tiff({ compression: 'lzw' }).toBuffer(), ext: 'tiff' }
    case 'GIF': return { data: await image.gif().toBuffer(), ext: 'gif' }
    case 'AVIF': return { data: await image.avif({ quality: q }).toBuffer(), ext: 'avif' }
    case 'BMP': {
      const png = await image.flatten({ background: '#ffffff' }).png().toBuffer()
      return { data: await magickConvert(png, MagickFormat.Png, MagickFormat.Bmp), ext: 'bmp' }
    }
    case 'ICNS': return { data: await toIcns(image), ext: 'icns' }
    case 'JPEG 2000': {
      const png = await image.png().toBuffer()
      return { data: await magickConvert(png, MagickFormat.Png, MagickFormat.Jp2, quality), ext: 'jp2' }
    }
  }
}

export async function convert(path: string, format: ConverterFormat, quality: number, edge: number) {
  return encode(await decode(path, edge), format, quality)
}

/** CompressionEngine.image: Auto keeps transparency as PNG, otherwise JPEG on white. */
export async function compressImage(path: string, format: 'Auto' | 'JPEG' | 'PNG', quality: number, maxEdge: number) {
  const image = await decode(path, maxEdge)
  const selected = format === 'Auto' ? ((await hasAlpha(image)) ? 'PNG' : 'JPEG') : format
  return encode(image, selected, quality)
}

/** A preview for the interface (any supported format), at most `edge` pixels on its longest side. */
export async function preview(path: string, edge = 1400): Promise<{ data: Buffer; mime: string; width: number; height: number }> {
  const image = await decode(path, edge)
  const { data, info } = await image.clone().png().toBuffer({ resolveWithObject: true })
  return { data, mime: 'image/png', width: info.width, height: info.height }
}

/** Full size after orientation — used by the Image Splitter. */
export async function dimensions(path: string): Promise<{ width: number; height: number }> {
  const { info } = await (await open(path)).png({ compressionLevel: 0 }).toBuffer({ resolveWithObject: true })
  return { width: info.width, height: info.height }
}

/** Image Splitter export: slide i shows the source from x = i·tile + offset, padded or cropped like the Mac app. */
export async function exportSlices(path: string, plan: SlicePlan, jpeg: boolean, folder: string, progress: (value: number) => void): Promise<void> {
  const source = await (await open(path)).ensureAlpha().raw().toBuffer({ resolveWithObject: true })
  const { width, height } = source.info
  if (width !== plan.width || height !== plan.height) fail('The image changed since it was opened. Open it again.')
  const raw = { raw: { width, height, channels: 4 as const } }
  for (let i = 0; i < plan.count; i++) {
    const left = i * plan.tile + plan.offset
    const from = Math.max(0, left), to = Math.min(width, left + plan.tile)
    const background = jpeg ? { r: 255, g: 255, b: 255, alpha: 1 } : { r: 0, g: 0, b: 0, alpha: 0 }
    let slide = sharp({ create: { width: plan.tile, height, channels: 4, background } })
    if (to > from) {
      const piece = await sharp(source.data, raw).extract({ left: from, top: 0, width: to - from, height }).png().toBuffer()
      slide = sharp(await slide.composite([{ input: piece, left: from - left, top: 0 }]).png().toBuffer())
    }
    const data = jpeg ? await slide.flatten({ background: '#ffffff' }).jpeg({ quality: 95 }).toBuffer() : await slide.png().toBuffer()
    await fs.writeFile(join(folder, `${i + 1}.${jpeg ? 'jpg' : 'png'}`), data)
    progress((i + 1) / plan.count)
  }
}

/** PDF page material for Images → PDF: JPEG or PNG bytes and the page size in points (72 dpi unless the image says otherwise). */
export async function imageForPdf(path: string): Promise<{ data: Buffer; kind: 'jpg' | 'png'; width: number; height: number }> {
  const kind = ext(path)
  const image = await open(path)
  const meta = await sharp(await image.clone().png().toBuffer()).metadata()
  const density = kind === 'svg' ? 72 : (await sharp(path).metadata().catch(() => ({ density: 72 }))).density || 72
  const width = ((meta.width ?? 1) * 72) / density, height = ((meta.height ?? 1) * 72) / density
  if (kind === 'jpg' || kind === 'jpeg') {
    const original = await sharp(path).metadata()
    if (!original.orientation || original.orientation === 1) return { data: await fs.readFile(path), kind: 'jpg', width, height }
    return { data: await image.jpeg({ quality: 92 }).toBuffer(), kind: 'jpg', width, height }
  }
  return { data: await image.png().toBuffer(), kind: 'png', width, height }
}
