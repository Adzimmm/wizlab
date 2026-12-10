import { createRoot } from 'react-dom/client'
import './styles.css'
import { App } from './App'
import { app } from './store'
import { wiz } from './api'
import { startRecovery } from './views/pdf/model'

// Files dropped outside a drop area must never open inside the window.
window.addEventListener('dragover', (e) => e.preventDefault())
window.addEventListener('drop', (e) => e.preventDefault())

async function boot() {
  const [settings, history, dark, version] = await Promise.all([wiz.settings.get(), wiz.history.list(), wiz.isDark(), wiz.version()])
  app.set({ settings, history, dark, version })
  wiz.onThemeUpdated((value) => app.set({ dark: value }))
  createRoot(document.getElementById('root')!).render(<App />)
  startRecovery()
  // Automated UI tests only: open files without the system file dialog.
  if ((wiz as unknown as { testMode?: boolean }).testMode) {
    const [{ pdfAdd, pdf }, { splitterLoad }, { gifLoad, gif }, { converterAdd }, { compressorAdd }, { download }, store] = await Promise.all([
      import('./views/pdf/model'), import('./views/Splitter'), import('./views/VideoGif'), import('./views/Converter'), import('./views/Compressor'), import('./views/Downloader'), import('./store')
    ])
    const [{ readMarks }, { PDFDocument }, { ocrPage }, { loadPdf }] = await Promise.all([import('./views/pdf/annots'), import('pdf-lib'), import('./views/pdf/ocr'), import('./views/pdf/render')])
    const marksNow = async () => { const bytes = pdf.get().bytes; return bytes ? readMarks(await PDFDocument.load(bytes)) : [] }
    const ocrFirstPage = async () => { const doc = await loadPdf(pdf.get().bytes!); try { return await ocrPage(doc, 0) } finally { void doc.loadingTask.destroy() } }
    const pageText = async (index: number) => { const doc = await loadPdf(pdf.get().bytes!); try { const c = await (await doc.getPage(index + 1)).getTextContent(); return c.items.map((i) => ('str' in i ? i.str : '')).join(' ') } finally { void doc.loadingTask.destroy() } }
    Object.assign(window, { __wizTest: { pdfAdd, pdf, splitterLoad, gifLoad, gif, converterAdd, compressorAdd, download, marksNow, ocrFirstPage, pageText, ...store } })
  }
}
void boot()
