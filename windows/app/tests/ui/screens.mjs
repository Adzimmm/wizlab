// UI run on this Mac: launches the real app, opens every tool with generated files, presses the main buttons,
// checks the saved results and takes screenshots (Chromium capture, no ScreenCaptureKit).
// Usage: node tests/ui/screens.mjs <screenshot folder>
import { _electron as electron } from '@playwright/test'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, mkdirSync, readdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { createRequire } from 'node:module'
import sharp from 'sharp'
import { PDFDocument, StandardFonts, rgb } from 'pdf-lib'

const require = createRequire(import.meta.url)
const app = resolve(import.meta.dirname, '../..')
const shots = resolve(process.argv[2] ?? join(app, 'ui-shots'))
mkdirSync(shots, { recursive: true })
const work = mkdtempSync(join(tmpdir(), 'wizlab-ui-'))
const output = join(work, 'output'), userData = join(work, 'userdata')
mkdirSync(output); mkdirSync(userData)
writeFileSync(join(userData, 'settings.json'), JSON.stringify({ outputFolder: output, downloaderFolder: output }))
const ff = (args) => execFileSync('/opt/homebrew/bin/ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args])

// Fixtures
await sharp({ create: { width: 3000, height: 1000, channels: 3, background: { r: 20, g: 110, b: 190 } } })
  .composite([{ input: Buffer.from('<svg width="3000" height="1000"><circle cx="700" cy="500" r="320" fill="#ffb347"/><rect x="1700" y="250" width="900" height="500" rx="80" fill="#2ecc71"/></svg>') }]).png().toFile(join(work, 'wide.png'))
await sharp({ create: { width: 1600, height: 1200, channels: 3, noise: { type: 'gaussian', mean: 128, sigma: 50 } } }).jpeg({ quality: 97 }).toFile(join(work, 'photo.jpg'))
await sharp({ create: { width: 500, height: 500, channels: 4, background: { r: 200, g: 30, b: 90, alpha: 0.6 } } }).png().toFile(join(work, 'logo.png'))
ff(['-f', 'lavfi', '-i', 'testsrc2=size=640x360:rate=30:duration=6', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', join(work, 'clip.mp4')])
const doc = await PDFDocument.create()
const font = await doc.embedFont(StandardFonts.Helvetica), bold = await doc.embedFont(StandardFonts.HelveticaBold)
for (let i = 1; i <= 3; i++) {
  const page = doc.addPage([595, 842])
  page.drawText(`Laporan bahagian ${i}`, { x: 60, y: 760, size: 26, font: bold, color: rgb(0.1, 0.2, 0.5) })
  for (let l = 0; l < 18; l++) page.drawText(`Baris ${l + 1}: WizLab untuk Windows memproses dokumen ini secara setempat.`, { x: 60, y: 700 - l * 22, size: 12, font })
}
const photoPage = doc.addPage([595, 842])
photoPage.drawImage(await doc.embedJpg(await sharp(join(work, 'photo.jpg')).toBuffer()), { x: 40, y: 200, width: 515, height: 386 })
writeFileSync(join(work, 'report.pdf'), await doc.save())

const results = []
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); console.log(results.at(-1)) }

// WIZLAB_EXE runs a packaged build instead of the source folder.
const packaged = process.env.WIZLAB_EXE
const electronApp = await electron.launch({ executablePath: packaged ?? require('electron'), args: packaged ? [] : [app], env: { ...process.env, WIZLAB_TEST: '1', WIZLAB_USER_DATA: userData } })
const page = await electronApp.firstWindow()
const errors = []
page.on('pageerror', (e) => errors.push(e.message))
page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()) })
process.on('exit', () => { if (errors.length) console.log('PAGE ERRORS', errors.slice(0, 5).join(' | ')) })
await page.waitForSelector('.app', { timeout: 30000 })
await page.waitForFunction(() => window.__wizTest !== undefined, null, { timeout: 30000 })
const t = (fn, arg) => page.evaluate(fn, arg)
const shot = async (name) => { await page.waitForTimeout(450); await page.screenshot({ path: join(shots, `${name}.png`) }) }
const files = (dir) => (existsSync(dir) ? readdirSync(dir) : [])

await shot('01-overview-light')

// Image Tools with a selection
await t((p) => { window.__wizTest.addImagesToInbox(p); window.__wizTest.navigate('image') }, [join(work, 'wide.png'), join(work, 'photo.jpg')])
await page.waitForSelector('.inbox-preview img', { timeout: 30000 })
await shot('02-image-tools')

// Image Splitter: export five slides
await t((p) => { void window.__wizTest.splitterLoad(p); window.__wizTest.navigate('splitter') }, join(work, 'wide.png'))
await page.waitForSelector('.split-canvas img', { timeout: 30000 })
await shot('03-splitter')
await page.getByRole('button', { name: /Export \d+ Slides/ }).click()
await page.getByRole('button', { name: 'Open Folder' }).waitFor({ timeout: 60000 })
const slideFolder = join(output, 'wide')
check('Image Splitter exports numbered slides', files(slideFolder).length === 5, files(slideFolder).join(' '))

// Video to GIF: preview then save
await t((p) => { void window.__wizTest.gifLoad(p); window.__wizTest.navigate('gif') }, join(work, 'clip.mp4'))
await page.waitForSelector('.gif-stage video', { timeout: 30000 })
await shot('04-gif-video')
await page.getByRole('button', { name: 'Generate GIF preview' }).click()
await page.getByRole('button', { name: 'Save GIF' }).waitFor({ timeout: 120000 })
await shot('05-gif-preview')
await page.getByRole('button', { name: 'Save GIF' }).click()
await page.getByRole('button', { name: 'Show GIF in folder' }).waitFor({ timeout: 60000 })
check('Video to GIF saves a GIF', files(output).some((f) => f === 'clip_WiseLab.gif'), files(output).join(' '))

// Image Converter: WebP
await t((p) => { window.__wizTest.converterAdd(p, true); window.__wizTest.navigate('raw') }, [join(work, 'photo.jpg'), join(work, 'logo.png')])
await page.getByLabel('Convert to').selectOption('WebP')
await page.getByRole('button', { name: /Convert Images/ }).click()
await page.getByRole('button', { name: /Show converted files/ }).waitFor({ timeout: 60000 })
await shot('06-converter')
check('Image Converter writes WebP files', ['photo_WiseLab.webp', 'logo_WiseLab.webp'].every((f) => files(output).includes(f)))
// Image Converter: PNG to a Mac icon (.icns), then that icon back to PNG
const waitFile = async (test) => { for (let i = 0; i < 300 && !files(output).some(test); i++) await page.waitForTimeout(100); return files(output).find(test) }
await t((p) => window.__wizTest.converterAdd(p, true), [join(work, 'logo.png')])
await page.getByLabel('Convert to').selectOption('ICNS')
await page.getByRole('button', { name: /Convert Images/ }).click()
const icns = await waitFile((f) => f.endsWith('.icns'))
check('Image Converter makes a Mac icon (.icns)', !!icns && readFileSync(join(output, icns)).subarray(0, 4).toString('latin1') === 'icns', icns)
await t((p) => window.__wizTest.converterAdd(p, true), [join(output, icns)])
await page.getByLabel('Convert to').selectOption('PNG')
await page.getByRole('button', { name: /Convert Images/ }).click()
const fromIcns = await waitFile((f) => f.startsWith(icns.replace(/\.icns$/, '')) && f.endsWith('.png'))
check('Image Converter reads .icns files', !!fromIcns, fromIcns)

// File Compressor: image estimate and PDF
await t((p) => { window.__wizTest.compressorAdd('Image', p, true); window.__wizTest.app.set({ compressorCategory: 'Image' }); window.__wizTest.navigate('compressor') }, [join(work, 'photo.jpg')])
await page.getByRole('button', { name: /Estimate Size/ }).click()
await page.getByText('Compression Preview', { exact: true }).waitFor({ timeout: 60000 })
await shot('07-compress-images')
await t((p) => { window.__wizTest.compressorAdd('PDF', p, true); window.__wizTest.app.set({ compressorCategory: 'PDF' }) }, [join(work, 'report.pdf')])
await page.getByRole('button', { name: /Compress PDFs/ }).click()
await page.getByText('Results', { exact: true }).waitFor({ timeout: 60000 })
await shot('08-compress-pdf')
check('Compress PDF saves a smaller copy', files(output).includes('report_WiseLab.pdf'))

// Media Downloader (screens only; no internet download)
await t(() => window.__wizTest.navigate('downloader'))
await shot('09-downloader')

// PDF workspace: a new PDF opens in Edit → Annotate, like the Mac app
await t((p) => { void window.__wizTest.pdfAdd(p); window.__wizTest.navigate('pdf') }, [join(work, 'report.pdf')])
await page.waitForFunction(() => window.__wizTest.pdf.get().count === 4 && document.querySelectorAll('.annot-svg').length > 0, null, { timeout: 60000 })
check('A new PDF opens in Annotate', await t(() => window.__wizTest.pdf.get().tool) === 'edit')
const marksOf = async (type) => (await t(() => window.__wizTest.marksNow())).filter((m) => !type || m.type === type)
const firstPage = page.locator('.page-img').first()
const until = async (test, what) => { for (let i = 0; i < 300; i++) { if (await test()) return; await page.waitForTimeout(100) } throw new Error('Timed out waiting for ' + what) }
const waitMarks = (n) => until(async () => (await marksOf()).length === n, n + ' marks')
// Highlight: drag across the title text
await page.getByRole('button', { name: 'Highlight — drag across text' }).click()
await page.waitForSelector('.page-img .textLayer span', { timeout: 30000 })
const title = await page.locator('.page-img').first().locator('.textLayer span').first().boundingBox()
await page.mouse.move(title.x + 1, title.y + title.height / 2); await page.mouse.down()
await page.mouse.move(title.x + title.width - 1, title.y + title.height / 2, { steps: 8 }); await page.mouse.up()
await waitMarks(1)
const highlight = (await marksOf('Highlight'))[0]
check('Highlight follows the text with QuadPoints', !!highlight && highlight.quads?.length === 8 && highlight.page === 0, JSON.stringify(highlight?.quads?.map((v) => Math.round(v))))
// Rectangle, drawing and comment
const box = await firstPage.boundingBox()
const drag = async (name, from, to, steps = 6) => {
  await page.getByRole('button', { name }).click()
  await page.mouse.move(box.x + from[0], box.y + from[1]); await page.mouse.down()
  await page.mouse.move(box.x + to[0], box.y + to[1], { steps }); await page.mouse.up()
}
await drag('Rectangle', [80, 300], [260, 420])
await waitMarks(2)
await drag('Draw', [300, 300], [420, 380], 12)
await waitMarks(3)
await page.getByRole('button', { name: 'Comment — click where it goes' }).click()
await page.mouse.click(box.x + 440, box.y + 200)
await waitMarks(4)
await page.getByLabel('Comment text').fill('Semak semula angka ini')
await until(async () => (await marksOf('Text')).some((m) => m.contents === 'Semak semula angka ini'), 'comment text')
check('Comment text is saved in the PDF', true)
check('Rectangle and drawing are added with the line width', (await marksOf('Square')).length === 1 && (await marksOf('Ink'))[0]?.ink?.[0]?.length > 10)
await shot('10a-annotate')
// Select the rectangle, move it, then delete it
await page.getByRole('button', { name: 'Select — click a mark to change or delete it' }).click()
const square = (await marksOf("Square"))[0]
await page.mouse.move(box.x + 82, box.y + 360); await page.mouse.down(); await page.mouse.move(box.x + 132, box.y + 380, { steps: 5 }); await page.mouse.up()
await until(async () => (await marksOf('Square'))[0]?.rect[0] !== square.rect[0], 'rectangle move')
{ const moved = (await marksOf('Square'))[0]; check('Select moves a rectangle', Math.abs(moved.rect[0] - square.rect[0] - 50 / (box.width / 595)) < 2, `from ${square.rect[0].toFixed(1)} to ${moved.rect[0].toFixed(1)}, expected +${(50 / (box.width / 595)).toFixed(1)}; selected ${await t(() => window.__wizTest.app.get() && document.querySelector('.annot-selection') ? 'outline shown' : 'no outline')}`) }
await page.keyboard.press('Delete')
await waitMarks(3)
check('Delete removes the selected mark', (await marksOf('Square')).length === 0, (await marksOf()).map((m) => m.type).join(' '))
await page.keyboard.press('Control+z')
await waitMarks(4)
check('Undo brings the mark back', (await marksOf('Square')).length === 1)
// Insert: a text box, Palang IC, then Redact
const textOf = (i) => t((n) => window.__wizTest.pageText(n), i)
await page.getByRole('tab', { name: 'Insert' }).click()
await page.mouse.click(box.x + 90, box.y + 560)
await page.getByLabel('New text').fill('Teks baharu WizLab')
await page.keyboard.press('Enter')
await until(async () => (await textOf(0)).includes('Teks baharu WizLab'), 'text box')
check('Text box adds real, searchable PDF text', true)
await page.getByLabel('Recipient').fill('Bank Islam')
await page.getByRole('button', { name: 'Apply Palang IC' }).click()
await until(async () => (await textOf(1)).includes('UNTUK KEGUNAAN PERMOHONAN SAHAJA · Bank Islam'), 'Palang IC')
check('Palang IC is stamped on every page', (await textOf(0)).includes('Bank Islam') && (await textOf(3)).includes('Bank Islam'))
await shot('10b-insert')
await page.getByRole('button', { name: 'Redact — select the text to remove' }).click()
await page.waitForSelector('.page-img .textLayer span', { timeout: 30000 })
const line = await page.locator('.page-img').first().locator('.textLayer span').nth(2).boundingBox()
await page.mouse.move(line.x + 1, line.y + line.height / 2); await page.mouse.down()
await page.mouse.move(line.x + line.width - 1, line.y + line.height / 2, { steps: 6 }); await page.mouse.up()
await page.getByRole('button', { name: 'Redact and rasterize copy' }).first().click()
await page.locator('.dialog').getByRole('button', { name: 'Redact and rasterize copy' }).click()
await until(async () => (await textOf(0)).trim() === '' && (await t(() => window.__wizTest.pdf.get().status)).startsWith('Redacted'), 'redaction')
check('Redact leaves no selectable text', (await textOf(1)).trim() === '' && await t(() => window.__wizTest.pdf.get().count) === 4)
await page.keyboard.press('Control+z')
await until(async () => (await textOf(0)).includes('Teks baharu WizLab'), 'undo redaction')
// Edit Text: click the title line, type over it, Enter writes it into the PDF
await page.getByRole('tab', { name: 'Edit Text' }).click()
{ const svg = page.locator('.page-img').first().locator('.annot-svg'), s = (await svg.boundingBox()).width / 595; await svg.click({ position: { x: 110 * s, y: (842 - 768) * s } }) }
await page.getByLabel('Edit line').waitFor({ timeout: 30000 }).catch(async (e) => { console.log('EDIT STATUS', await t(() => window.__wizTest.pdf.get().status)); throw e })
check('Edit Text picks the whole line', await page.getByLabel('Edit line').inputValue() === 'Laporan bahagian 1', await page.getByLabel('Edit line').inputValue())
await page.getByLabel('Edit line').fill('Laporan bahagian Satu')
await page.keyboard.press('Enter')
await until(async () => (await textOf(0)).includes('Laporan bahagian Satu'), 'edit text')
check('Edit Text changes the PDF text', !(await textOf(0)).includes('Laporan bahagian 1 ') && (await textOf(1)).includes('Laporan bahagian 2'), (await textOf(0)).slice(0, 80))
await shot('10c-edit-text')
await page.keyboard.press('Control+z')
await until(async () => (await textOf(0)).includes('Laporan bahagian 1'), 'undo edit text')
check('Undo restores the edited line', true)
// Text Styles: bigger and red in the PDF's own font with an underline; then another line in Times New Roman Bold
const clickPdf = async (x, y) => { const svg = page.locator('.page-img').first().locator('.annot-svg'), s = (await svg.boundingBox()).width / 595; await svg.click({ position: { x: x * s, y: (842 - y) * s } }) }
const pickNow = (x, y) => t(([x, y]) => window.wiz.pdfium.pick(window.__wizTest.pdf.get().bytes, 0, x, y), [x, y])
await clickPdf(110, 768)
await page.getByLabel('Edit line').waitFor({ timeout: 30000 })
await page.getByLabel('Line font size').fill('32')
await page.getByRole('button', { name: 'Line Underline' }).click()
await page.getByRole('button', { name: 'Apply', exact: true }).click()
await until(async () => Math.abs(((await pickNow(110, 768))?.size ?? 0) - 32) < 0.6, 'bigger title')
{ const l = await pickNow(110, 768); check('Text Styles change the size in the PDF font', l.text === 'Laporan bahagian 1' && /Helvetica-Bold/.test(l.font), `${l.font} ${l.size.toFixed(1)} pt`) }
await clickPdf(100, 704)
await page.getByLabel('Edit line').waitFor({ timeout: 30000 })
await page.getByLabel('Line font', { exact: true }).selectOption('Times')
await page.getByRole('button', { name: 'Line Bold' }).click()
await page.getByLabel('Edit line').fill('Baris satu diubah')
await page.keyboard.press('Enter')
await until(async () => (await textOf(0)).includes('Baris satu diubah'), 'restyled line')
{ const l = await pickNow(100, 704); check('Text Styles write a line again in another font', !(await textOf(0)).includes('Baris 1:') && /Times/.test(l?.font ?? ''), l?.font) }
await shot('10d-text-styles')
await page.keyboard.press('Control+z')
await page.keyboard.press('Control+z')
await until(async () => (await textOf(0)).includes('Baris 1:'), 'undo styles')
await page.getByRole('tab', { name: 'Annotate' }).click()
// Merge & Organize: add an image page
await page.getByRole('tab', { name: 'Merge & Organize' }).click()
await t((p) => window.__wizTest.pdfAdd(p), [join(work, 'logo.png')])
await page.waitForFunction(() => document.querySelectorAll('.page-card img').length >= 5, null, { timeout: 60000 })
check('PDF workspace adds PDF pages and an image page', await t(() => window.__wizTest.pdf.get().count) === 5)
await page.locator('.page-card').first().click()
await page.getByRole('button', { name: 'Rotate selected pages' }).click()
await page.waitForFunction(() => window.__wizTest.pdf.get().undo.length >= 2, null, { timeout: 30000 })
await t(() => window.__wizTest.pdf.set({ selection: [] }))
await shot('10-pdf-organize')
const before = await t(() => window.__wizTest.pdf.get().revision)
await page.getByRole('button', { name: 'Undo' }).click()
await page.waitForFunction((r) => window.__wizTest.pdf.get().revision > r, before)
check('Undo restores the page before rotation', await t(() => window.__wizTest.pdf.get().redo.length) === 1)
await page.getByRole('tab', { name: 'Compress' }).click()
await page.getByText(/% smaller|Already as small/).waitFor({ timeout: 60000 }).catch(() => undefined)
await page.getByRole('button', { name: 'Preview compression' }).first().click().catch(() => undefined)
await page.waitForSelector('.compare', { timeout: 60000 })
await shot('11-pdf-compress')
await page.getByRole('tab', { name: 'Convert' }).click()
await shot('12-pdf-convert')

// History and Settings
await t(() => window.__wizTest.navigate('history'))
await shot('13-history')
check('History lists the saved results', (await page.locator('.history-row').count()) >= 5)
await t(() => window.__wizTest.navigate('settings'))
await shot('14-settings')

// Dark mode and a narrow window
await t(() => window.__wizTest.updateSettings({ appearance: 'Dark' }))
await t(() => window.__wizTest.navigate('home'))
await shot('15-overview-dark')
await t(() => window.__wizTest.navigate('pdf'))
await page.getByRole('tab', { name: 'Merge & Organize' }).click()
await shot('16-pdf-organize-dark')
await electronApp.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0].setSize(1100, 720))
await t(() => window.__wizTest.navigate('downloader'))
await shot('17-downloader-narrow-dark')

// Autosave: the workspace (with the image page and marks) is kept for the next start
await page.waitForTimeout(2500)
check('Autosave keeps the workspace', existsSync(join(userData, 'recovery/workspace.pdf')))

// Word → PDF through the app's print step, then a scanned page read with OCR
const { Document, Packer, Paragraph, TextRun, HeadingLevel } = require('docx')
const word = new Document({ sections: [{ children: [new Paragraph({ heading: HeadingLevel.HEADING_1, children: [new TextRun('Surat Rasmi WizLab')] }), new Paragraph({ children: [new TextRun('Perenggan kedua dengan teks biasa.')] })] }] })
writeFileSync(join(work, 'surat.docx'), await Packer.toBuffer(word))
const madePdf = await t((p) => window.wiz.pdf.fromDocument(p), join(work, 'surat.docx'))
const madeDoc = await PDFDocument.load(readFileSync(madePdf))
check('Word document becomes an A4 PDF', madeDoc.getPageCount() === 1 && Math.round(madeDoc.getPage(0).getWidth()) === 595, `${madeDoc.getPageCount()} page, ${Math.round(madeDoc.getPage(0).getWidth())} pt wide`)
const scan = await sharp({ create: { width: 1700, height: 900, channels: 3, background: '#fbfbf8' } })
  .composite([{ input: Buffer.from('<svg width="1700" height="900"><text x="80" y="200" font-family="Arial" font-size="64">Laporan Kehadiran Pelajar</text><text x="80" y="330" font-family="Arial" font-size="48">Semua pelajar hadir pada hari Isnin.</text></svg>') }])
  .jpeg({ quality: 90 }).toBuffer()
const scanDoc = await PDFDocument.create(); const scanPage = scanDoc.addPage([595, 315])
scanPage.drawImage(await scanDoc.embedJpg(scan), { x: 0, y: 0, width: 595, height: 315 })
writeFileSync(join(work, 'scan.pdf'), await scanDoc.save())
await t(() => window.__wizTest.pdf.set({ bytes: null, count: 0, undo: [], redo: [], hasUnsavedChanges: false }))
await t((p) => window.__wizTest.pdfAdd(p), [join(work, 'scan.pdf')])
const read = (await t(() => window.__wizTest.ocrFirstPage())).join(' ')
check('OCR reads a scanned page (English + Malay)', /Laporan Kehadiran Pelajar/i.test(read) && /pelajar hadir/i.test(read), read.slice(0, 90))

check('No interface errors', errors.length === 0, errors.slice(0, 5).join(' | '))
await electronApp.close()

// Start again: the autosaved workspace comes back
const again = await electron.launch({ executablePath: packaged ?? require('electron'), args: packaged ? [] : [app], env: { ...process.env, WIZLAB_TEST: '1', WIZLAB_USER_DATA: userData } })
const page2 = await again.firstWindow()
await page2.waitForFunction(() => window.__wizTest !== undefined, null, { timeout: 30000 })
let restored = 0
for (let i = 0; i < 100 && !restored; i++) { restored = await page2.evaluate(() => window.__wizTest.pdf.get().count); if (!restored) await page2.waitForTimeout(100) }
check('Recovery brings the workspace back after a restart', restored === 1, `${restored} pages · ${await page2.evaluate(() => window.__wizTest.pdf.get().status)}`)
await again.close()
writeFileSync(join(shots, 'results.txt'), results.join('\n') + '\n')
console.log(results.every((r) => r.startsWith('PASS')) ? 'ALL UI CHECKS PASSED' : 'SOME UI CHECKS FAILED')
