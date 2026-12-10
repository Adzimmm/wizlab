// Engine checks that run on this Mac with the same code the Windows build uses (sharp, magick-wasm, pdf-lib, ffmpeg, yt-dlp).
import { beforeAll, describe, expect, it } from 'vitest'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, promises as fs, readdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import sharp from 'sharp'
import { PDFDocument, PDFName, PDFRawStream, StandardFonts } from 'pdf-lib'
import { unzipSync, strFromU8 } from 'fflate'
import * as images from '../../src/main/engines/images'
import { compressPdf, compressPresets } from '../../src/main/engines/pdf'
import { writeDocument } from '../../src/main/engines/docwriters'
import { documentToHtml, rtfToHtml } from '../../src/main/engines/documents'
import { gifSize, probeVideo, renderGif } from '../../src/main/engines/media'
import { Download, baseArgs, formatArgs, normalizeUrl, validUrl } from '../../src/main/engines/downloader'
import { outputBase, saveOutput } from '../../src/main/output'
import { sanitize, defaultSettings } from '../../src/main/store'
import { slicePlan } from '../../src/shared/slices'

const app = resolve(__dirname, '../..')
const work = mkdtempSync(join(tmpdir(), 'wizlab-engine-'))
const tools = { ffmpeg: '/opt/homebrew/bin/ffmpeg', ffprobe: '/opt/homebrew/bin/ffprobe', ytdlp: join(process.env.HOME!, '.adzim_downloader/venv/bin/yt-dlp') }
const policy = { folder: join(work, 'out'), suffix: '_WiseLab', replace: false }
const ff = (args: string[]) => execFileSync(tools.ffmpeg, ['-hide_banner', '-loglevel', 'error', '-y', ...args])
const probe = (file: string) => JSON.parse(execFileSync(tools.ffprobe, ['-v', 'error', '-print_format', 'json', '-show_format', '-show_streams', file]).toString())

beforeAll(async () => {
  images.configureImages({ magickWasm: join(app, 'node_modules/@imagemagick/magick-wasm/dist/x86/magick.wasm') })
  await sharp({ create: { width: 1600, height: 900, channels: 3, background: { r: 30, g: 120, b: 200 } } }).composite([{ input: Buffer.from('<svg width="1600" height="900"><circle cx="800" cy="450" r="300" fill="orange"/></svg>') }]).jpeg({ quality: 95 }).toFile(join(work, 'photo.jpg'))
  await sharp({ create: { width: 400, height: 300, channels: 4, background: { r: 255, g: 0, b: 0, alpha: 0.5 } } }).png().toFile(join(work, 'alpha.png'))
  await sharp({ create: { width: 3000, height: 1000, channels: 3, background: { r: 10, g: 200, b: 90 } } }).png().toFile(join(work, 'wide.png'))
  await fs.writeFile(join(work, 'icon.svg'), '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><rect width="64" height="32" fill="#0057B8"/></svg>')
})

describe('images', () => {
  it('converts to every output format with the right type', async () => {
    const expected: Record<string, string> = { PNG: 'png', JPEG: 'jpeg', AVIF: 'heif', TIFF: 'tiff', GIF: 'gif', WebP: 'webp' }
    for (const format of images.converterFormats) {
      const { data, ext } = await images.convert(join(work, 'photo.jpg'), format, 0.8, 1280)
      expect(data.length, format).toBeGreaterThan(100)
      if (expected[format]) expect((await sharp(data).metadata()).format, format).toBe(expected[format])
      if (format === 'BMP') expect(data.subarray(0, 2).toString(), format).toBe('BM')
      if (format === 'JPEG 2000') expect(ext).toBe('jp2')
      if (format === 'ICNS') { expect(data.subarray(0, 4).toString('latin1')).toBe('icns'); expect(ext).toBe('icns'); continue }
      if (format !== 'BMP' && format !== 'JPEG 2000') expect(Math.max((await sharp(data).metadata()).width!, (await sharp(data).metadata()).height!)).toBe(1280)
    }
  })
  it('reads Mac icons (.icns): modern, old packed and its own output', async () => {
    // A real Apple icon from this Mac (PNG / JPEG 2000 entries), read-only.
    const system = '/System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/AirDrop.icns'
    if (existsSync(system)) {
      const png = await (await images.decode(system, 0)).png().toBuffer()
      const meta = await sharp(png).metadata()
      expect(meta.width).toBeGreaterThanOrEqual(256)
      expect(meta.width).toBe(meta.height)
    }
    // An old-style icon: 16x16 packed red picture (is32) with a half-transparent mask (s8mk).
    const plane = (v: number) => Buffer.from([0x80 + 128 - 3, v, 0x80 + 128 - 3, v])
    const is32 = Buffer.concat([plane(255), plane(0), plane(0)]), mask = Buffer.alloc(256, 128)
    const entry = (type: string, data: Buffer) => { const h = Buffer.alloc(8); h.write(type, 0, 'latin1'); h.writeUInt32BE(data.length + 8, 4); return Buffer.concat([h, data]) }
    const body = Buffer.concat([entry('is32', is32), entry('s8mk', mask)]), head = Buffer.alloc(8)
    head.write('icns', 0, 'latin1'); head.writeUInt32BE(body.length + 8, 4)
    await fs.writeFile(join(work, 'old.icns'), Buffer.concat([head, body]))
    const { data, info } = await (await images.decode(join(work, 'old.icns'), 0)).raw().toBuffer({ resolveWithObject: true })
    expect([info.width, info.height, info.channels]).toEqual([16, 16, 4])
    expect([...data.subarray(0, 4)]).toEqual([255, 0, 0, 128])
    // WizLab's own .icns: every size, read back by WizLab and by macOS (sips).
    const made = await images.convert(join(work, 'alpha.png'), 'ICNS', 1, 0)
    await fs.writeFile(join(work, 'made.icns'), made.data)
    const back = await sharp(await (await images.decode(join(work, 'made.icns'), 0)).png().toBuffer()).metadata()
    expect([back.width, back.height, back.hasAlpha]).toEqual([1024, 1024, true])
    const sips = execFileSync('/usr/bin/sips', ['-g', 'pixelWidth', '-g', 'format', join(work, 'made.icns')]).toString()
    expect(sips).toMatch(/pixelWidth: 1024/)
    expect(sips).toMatch(/format: icns/)
    await expect(images.decode(join(work, 'photo.jpg').replace('photo.jpg', 'missing.icns'), 0)).rejects.toThrow()
  })

  it('reads BMP through ImageMagick and SVG at its own size', async () => {
    const { data } = await images.convert(join(work, 'photo.jpg'), 'BMP', 0.8, 300)
    await fs.writeFile(join(work, 'picture.bmp'), data)
    const back = await images.convert(join(work, 'picture.bmp'), 'PNG', 0.8, 0)
    expect((await sharp(back.data).metadata()).width).toBe(300)
    const svg = await images.convert(join(work, 'icon.svg'), 'PNG', 0.8, 0)
    expect((await sharp(svg.data).metadata()).width).toBe(64)
  })
  it('compress Auto keeps transparency as PNG and flattens opaque photos to JPEG', async () => {
    expect((await images.compressImage(join(work, 'alpha.png'), 'Auto', 0.8, 0)).ext).toBe('png')
    const photo = await images.compressImage(join(work, 'photo.jpg'), 'Auto', 0.6, 800)
    expect(photo.ext).toBe('jpg')
    expect((await sharp(photo.data).metadata()).width).toBe(800)
  })
  it('splits a wide image into equal slides (pad and crop)', async () => {
    const pad = slicePlan(3000, 1000, 'Slides', 7, 1080, true)
    expect([pad.count, pad.tile, pad.total, pad.offset]).toEqual([7, 429, 3003, 0])
    const folder = join(work, 'slides'); await fs.mkdir(folder)
    await images.exportSlices(join(work, 'wide.png'), pad, false, folder, () => undefined)
    expect(readdirSync(folder).length).toBe(7)
    const last = await sharp(join(folder, '7.png')).metadata()
    expect([last.width, last.height, last.hasAlpha]).toEqual([429, 1000, true])
    const crop = slicePlan(3000, 1000, 'Width', 5, 1080, false)
    expect([crop.count, crop.tile, crop.offset]).toEqual([2, 1080, 420])
  })
  it('rejects animated images', async () => {
    ff(['-f', 'lavfi', '-i', 'testsrc=size=40x30:rate=5:duration=1', join(work, 'anim.gif')])
    expect((await sharp(join(work, 'anim.gif')).metadata()).pages).toBeGreaterThan(1)
    await expect(images.convert(join(work, 'anim.gif'), 'PNG', 0.8, 0)).rejects.toThrow(/frames or pages/)
  })
})

describe('pdf compression', () => {
  it('shrinks photo PDFs, keeps text and page count, and never grows a file', async () => {
    const doc = await PDFDocument.create()
    const font = await doc.embedFont(StandardFonts.Helvetica)
    const big = await sharp({ create: { width: 4000, height: 3000, channels: 3, background: { r: 120, g: 60, b: 30 } } })
      .composite([{ input: await sharp({ create: { width: 4000, height: 3000, channels: 3, background: 'black', noise: { type: 'gaussian', mean: 128, sigma: 40 } } }).png().toBuffer(), blend: 'overlay' }]).jpeg({ quality: 98 }).toBuffer()
    const raw = await sharp({ create: { width: 1200, height: 900, channels: 3, background: 'black', noise: { type: 'gaussian', mean: 120, sigma: 30 } } }).png().toBuffer()
    const jpg = await doc.embedJpg(big), png = await doc.embedPng(raw)
    for (const image of [jpg, png]) {
      const page = doc.addPage([595, 842])
      page.drawImage(image, { x: 20, y: 200, width: 555, height: 416 })
      page.drawText('WizLab compression text stays selectable', { x: 40, y: 100, size: 14, font })
    }
    const input = await doc.save()
    const output = await compressPdf(input, compressPresets[1])
    expect(output.length).toBeLessThan(input.length * 0.6)
    const check = await PDFDocument.load(output)
    expect(check.getPageCount()).toBe(2)
    const filters = [...check.context.enumerateIndirectObjects()].map(([, o]) => o).filter((o): o is PDFRawStream => o instanceof PDFRawStream && o.dict.get(PDFName.of('Subtype')) === PDFName.of('Image')).map((o) => String(o.dict.get(PDFName.of('Filter'))))
    expect(filters.every((f) => f === '/DCTDecode')).toBe(true)
    const text = await PDFDocument.create(); text.addPage().drawText('Only text', { font: await text.embedFont(StandardFonts.Helvetica) })
    const small = await text.save()
    expect((await compressPdf(small, compressPresets[0])).length).toBeLessThanOrEqual(small.length)
  })
})

describe('documents', () => {
  const blocks = [
    { kind: 'heading' as const, level: 1, runs: [{ text: 'Laporan Bulanan', bold: true, size: 20 }] },
    { kind: 'paragraph' as const, runs: [{ text: 'Teks biasa dan ' }, { text: 'tebal', bold: true }, { text: ' & <condong>', italic: true }] },
    { kind: 'pagebreak' as const },
    { kind: 'paragraph' as const, runs: [{ text: 'Halaman dua — ü ñ 😀' }] }
  ]
  it('writes DOCX, ODT, RTF, HTML, Markdown and text', async () => {
    const docx = unzipSync(await writeDocument(blocks, 'docx', 'Ujian'))
    expect(strFromU8(docx['word/document.xml'])).toContain('Laporan Bulanan')
    const odt = await writeDocument(blocks, 'odt', 'Ujian')
    expect(strFromU8(odt.subarray(30, 30 + 8))).toBe('mimetype')
    expect(strFromU8(unzipSync(odt)['content.xml'])).toContain('&lt;condong&gt;')
    const rtf = strFromU8(await writeDocument(blocks, 'rtf', 'Ujian'))
    expect(rtf.startsWith('{\\rtf1')).toBe(true); expect(rtf).toContain('\\page'); expect(rtf).toContain('\\u-10179?')
    expect(strFromU8(await writeDocument(blocks, 'html', 'Ujian'))).toContain('<strong>tebal</strong>')
    expect(strFromU8(await writeDocument(blocks, 'md', 'Ujian'))).toContain('# Laporan Bulanan')
    expect(strFromU8(await writeDocument(blocks, 'txt', 'Ujian'))).toContain('Halaman dua')
  })
})

describe('documents into PDF (HTML step)', () => {
  const blocks = [
    { kind: 'heading' as const, level: 1, runs: [{ text: 'Surat Rasmi', bold: true }] },
    { kind: 'paragraph' as const, runs: [{ text: 'Perkara ' }, { text: 'penting', bold: true }, { text: ' — sila ambil perhatian ü' }] }
  ]
  it('reads Word, RTF, OpenDocument, Markdown and text', async () => {
    for (const target of ['docx', 'rtf', 'odt', 'md', 'txt'] as const) {
      const file = join(work, `letter.${target}`)
      await fs.writeFile(file, await writeDocument(blocks, target, 'Surat'))
      const html = await documentToHtml(file)
      expect(html, target).toContain('Surat Rasmi')
      expect(html, target).toContain('penting')
      expect(html, target).toContain('@page { size: A4')
      if (target !== 'txt' && target !== 'md') expect(html, target).toMatch(/<(b|strong)>penting<\/(b|strong)>/)
      if (target === 'rtf' || target === 'odt' || target === 'docx') expect(html, target).toContain('ü')
    }
  })
  it('keeps unusual RTF pieces out of the text', () => {
    const html = rtfToHtml('{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}{\\*\\generator Word;}\\pard Satu\\par\\pard{\\i Dua} \\u8212? tiga\\par}')
    expect(html).toBe('<p>Satu</p><p><i>Dua</i> — tiga</p>')
  })
})

describe('video to gif', () => {
  it('probes a rotated phone video and renders a looping GIF of the right size', async () => {
    const video = join(work, 'clip.mp4')
    ff(['-f', 'lavfi', '-i', 'testsrc=size=640x360:rate=30:duration=4', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-metadata:s:v:0', 'rotate=90', video])
    const info = await probeVideo(tools, video)
    expect(info.duration).toBeGreaterThan(3.9)
    expect(gifSize(info, 480)).toEqual(info.width > info.height ? { width: 480, height: 270 } : { width: 270, height: 480 })
    const artifact = await renderGif(tools, info, { start: 0.5, end: 2.5, maxEdge: 320, fps: 10, loop: true }, join(work, 'gif'), () => undefined, new AbortController().signal)
    const meta = await sharp(artifact.path, { animated: true }).metadata()
    expect([meta.pageHeight ?? meta.height, meta.width].sort((a, b) => a! - b!)).toEqual([180, 320])
    expect(meta.pages).toBe(20)
    expect(meta.loop).toBe(0)
  })
})

describe('media downloader', () => {
  it('accepts only HTTPS links of the supported sites, even inside share text', () => {
    expect(normalizeUrl('Tengok ni! https://vt.tiktok.com/ZSabc123/ 😂')).toBe('https://vt.tiktok.com/ZSabc123/')
    expect(validUrl('https://www.youtube.com/watch?v=x')).toBe(true)
    expect(validUrl('http://www.youtube.com/watch?v=x')).toBe(false)
    expect(validUrl('https://evil.com/youtube.com')).toBe(false)
    expect(formatArgs('MP3', 'https://youtu.be/x')).toEqual(['-f', 'bestaudio/best', '-x', '--audio-format', 'mp3', '--audio-quality', '192K'])
    expect(formatArgs('MOV', 'https://www.tiktok.com/@a/video/1')).toEqual(['-f', 'best[ext=mp4]/best', '--merge-output-format', 'mov'])
    expect(formatArgs('MOV', 'https://youtu.be/x', true)).toEqual(['-f', 'best/bestvideo+bestaudio', '--merge-output-format', 'mkv'])
  })
  it('runs the real yt-dlp pipeline offline and saves every format', async () => {
    if (!existsSync(tools.ytdlp)) return
    const sources = { h264: join(work, 'h264.mp4'), vp9: join(work, 'vp9.webm') }
    ff(['-f', 'lavfi', '-i', 'testsrc=size=320x240:rate=25:duration=2', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=2', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-c:a', 'aac', '-shortest', sources.h264])
    ff(['-f', 'lavfi', '-i', 'testsrc=size=320x240:rate=25:duration=2', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=2', '-c:v', 'libvpx-vp9', '-deadline', 'realtime', '-c:a', 'libopus', '-shortest', sources.vp9])
    const expect_: Record<string, [string, string | null, string]> = { MP4: ['mp4', 'h264', 'aac'], MOV: ['mov', 'h264', 'aac'], MKV: ['matroska', null, ''], MP3: ['mp3', null, 'mp3'], WAV: ['wav', null, 'pcm_s16le'] }
    for (const [name, source] of Object.entries(sources)) {
      for (const [mode, [container, video, audio]] of Object.entries(expect_)) {
        const folder = join(work, `dl-${mode}-${name}`); await fs.mkdir(folder)
        const printed = execFileSync(tools.ytdlp, [...baseArgs(folder, '/opt/homebrew/bin'), ...formatArgs(mode, 'https://youtu.be/x'), '--enable-file-urls', '--', `file://${source}`]).toString()
        let file = printed.split('\n').find((l) => l.startsWith('WIZFILE '))!.slice(8).trim()
        if (mode === 'MOV' || mode === 'MKV') file = await new Download(tools, () => undefined).container(file, mode.toLowerCase() as 'mov' | 'mkv')
        expect(readdirSync(folder), `${mode} from ${name}`).toEqual([file.split('/').pop()])
        const info = probe(file)
        expect(info.format.format_name, `${mode} from ${name}`).toContain(container)
        const codec = (kind: string) => info.streams.filter((s: { codec_type: string }) => s.codec_type === kind).map((s: { codec_name: string }) => s.codec_name)
        if (video) expect(codec('video'), `${mode} from ${name}`).toEqual([video])
        if (audio) expect(codec('audio'), `${mode} from ${name}`).toEqual([audio])
        if (mode === 'MKV' && name === 'vp9') expect(codec('video')).toEqual(['vp9'])
        if (mode === 'MP3' || mode === 'WAV') expect(codec('video')).toEqual([])
      }
    }
  })
})

describe('output and settings', () => {
  it('names outputs like the Mac app and never overwrites unless asked', async () => {
    expect(outputBase('photo', '')).toBe('photo_WiseLab')
    expect(outputBase('a:b', 'x/y')).toBe('a-bx-y')
    const a = await saveOutput(new Uint8Array([1]), 'photo', 'png', policy)
    const b = await saveOutput(new Uint8Array([2]), 'photo', 'png', policy)
    expect([a, b].map((p) => p.split('/').pop())).toEqual(['photo_WiseLab.png', 'photo_WiseLab_2.png'])
    const c = await saveOutput(new Uint8Array([3]), 'photo', 'png', { ...policy, replace: true })
    expect(c).toBe(a); expect((await fs.readFile(a))[0]).toBe(3)
  })
  it('keeps settings valid', () => {
    const base = defaultSettings('/Downloads')
    const s = sanitize({ accentHex: '#123456', imageQuality: 7, downloaderVideoFormat: 'AVI', pdfCompressResolution: 123 } as never, base)
    expect([s.accentHex, s.imageQuality, s.downloaderVideoFormat, s.pdfCompressResolution]).toEqual(['#0057B8', 1, 'MP4', 144])
  })
})
