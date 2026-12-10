// Edit Text engine on this Mac with the same bridge source and PDFium build as the Windows DLLs.
import { describe, expect, it } from 'vitest'
import { join, resolve } from 'node:path'
import { PDFDocument, StandardFonts } from 'pdf-lib'
import { configurePdfium, pickLine, replaceLine } from '../../src/main/engines/pdfium'
import { getDocument } from 'pdfjs-dist/legacy/build/pdf.mjs'

const vendor = resolve(__dirname, '../../../vendor/darwin')
const textOf = async (data: Uint8Array) => {
  const doc = await getDocument({ data: data.slice() }).promise
  const c = await (await doc.getPage(1)).getTextContent()
  return c.items.map((i) => ('str' in i ? i.str : '')).join(' ')
}

describe('edit text (PDFium)', () => {
  it('picks a whole line and replaces it, keeping the rest of the page', async () => {
    configurePdfium({ pdfium: join(vendor, 'libpdfium.dylib'), bridge: join(vendor, 'libwizbridge.dylib') })
    const doc = await PDFDocument.create()
    const font = await doc.embedFont(StandardFonts.Helvetica)
    const page = doc.addPage([595, 842])
    // Letter-by-letter runs, like PDFs made by many apps.
    let x = 60
    for (const ch of 'Laporan Bulanan') { page.drawText(ch, { x, y: 700, size: 20, font }); x += font.widthOfTextAtSize(ch, 20) }
    page.drawText('Baris lain kekal sama', { x: 60, y: 600, size: 14, font })
    const data = await doc.save({ useObjectStreams: false })
    const line = await pickLine(data, 0, 80, 706)
    expect(line?.text.replace(/\s+/g, ' ')).toBe('Laporan Bulanan')
    expect(line!.group.length).toBeGreaterThan(5)
    const out = await replaceLine(data, line!, 'Laporan Tahunan')
    const text = await textOf(out.data)
    expect(text).toContain('Baris lain kekal sama')
    expect(text).not.toContain('Bulanan')
    if (!out.needsText) expect(text.replace(/\s+/g, '')).toContain('LaporanTahunan')
    expect(await pickLine(data, 0, 500, 300)).toBeNull()
  })
  it('changes size and colour in the PDF font, or removes the line for a rewrite', async () => {
    const doc = await PDFDocument.create()
    const bold = await doc.embedFont(StandardFonts.HelveticaBold)
    doc.addPage([595, 842]).drawText('Laporan bahagian 1', { x: 60, y: 760, size: 26, font: bold })
    const data = await doc.save()
    const line = (await pickLine(data, 0, 110, 768))!
    const out = await replaceLine(data, line, 'Laporan Satu', { size: 32, color: [0.8, 0.1, 0.1] })
    expect(out.needsText).toBe(false)
    expect(out.box![2] - out.box![0]).toBeGreaterThan(10)
    const again = (await pickLine(out.data, 0, 100, 770))!
    expect(again.text).toBe('Laporan Satu')
    expect(again.size).toBeCloseTo(32, 0)
    expect(again.color[0]).toBeCloseTo(0.8, 1)
    const removed = await replaceLine(data, line, 'Laporan Satu', { rewrite: true })
    expect(removed.needsText).toBe(true)
    expect(await textOf(removed.data)).not.toContain('Laporan')
  })
})
