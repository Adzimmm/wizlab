// Documents into PDF: Word (.docx), plain text, web pages, Markdown, Rich Text and OpenDocument become an A4 web page,
// which Chromium prints to PDF (PDFConvertEngine.pdf(fromDocument:) on the Mac lays text out on A4 the same way).
import { promises as fs } from 'node:fs'
import { extname } from 'node:path'
import { unzipSync, strFromU8 } from 'fflate'
import mammoth from 'mammoth'
import { marked } from 'marked'

export const documentExtensions = ['docx', 'txt', 'html', 'htm', 'md', 'markdown', 'rtf', 'odt']
const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

export const pageStyle = `@page { size: A4; margin: 20mm 18mm; }
html { -webkit-print-color-adjust: exact; }
body { font: 11pt/1.45 'Segoe UI', Arial, sans-serif; color: #111; margin: 0; }
img { max-width: 100%; height: auto; } table { border-collapse: collapse; } td, th { border: 1px solid #bbb; padding: 4px 6px; }
pre { white-space: pre-wrap; word-wrap: break-word; font: 10.5pt/1.4 Consolas, 'Courier New', monospace; }
h1 { font-size: 20pt; } h2 { font-size: 16pt; } h3 { font-size: 13pt; }`

/** RTF → HTML for ordinary documents: paragraphs, line breaks, tabs, bold, italic, underline, sizes and Unicode. */
export function rtfToHtml(rtf: string): string {
  let i = 0, depth = 0, out = '', skipDepth = -1
  const stack: { b: boolean; i: boolean; u: boolean; fs: number; uc: number }[] = []
  let state = { b: false, i: false, u: false, fs: 24, uc: 1 }
  let pending = 0
  let paragraph = ''
  const flush = () => { out += `<p>${paragraph || '&nbsp;'}</p>`; paragraph = '' }
  const text = (s: string) => {
    if (skipDepth >= 0) return
    if (pending > 0) { const cut = Math.min(pending, s.length); pending -= cut; s = s.slice(cut); if (!s) return }
    let t = escape(s)
    if (state.b) t = `<b>${t}</b>`
    if (state.i) t = `<i>${t}</i>`
    if (state.u) t = `<u>${t}</u>`
    if (state.fs !== 24) t = `<span style="font-size:${state.fs / 2}pt">${t}</span>`
    paragraph += t
  }
  const skipWords = ['fonttbl', 'colortbl', 'stylesheet', 'info', 'pict', 'header', 'footer', 'footnote', 'listtable', 'listoverridetable', 'themedata', 'colorschememapping', 'latentstyles', 'datastore', 'xmlnstbl', 'rsidtbl', 'generator']
  while (i < rtf.length) {
    const c = rtf[i]
    if (c === '{') { stack.push({ ...state }); depth++; i++; continue }
    if (c === '}') { state = stack.pop() ?? state; depth--; if (skipDepth > depth) skipDepth = -1; i++; continue }
    if (c === '\\') {
      const next = rtf[i + 1]
      if (next === '\\' || next === '{' || next === '}') { text(next); i += 2; continue }
      if (next === '*') { if (skipDepth < 0) skipDepth = depth; i += 2; continue }
      if (next === "'") {
        const code = parseInt(rtf.slice(i + 2, i + 4), 16)
        if (!Number.isNaN(code)) text(new TextDecoder('windows-1252').decode(new Uint8Array([code])))
        i += 4; continue
      }
      const m = /^\\([a-zA-Z]+)(-?\d+)? ?/.exec(rtf.slice(i, i + 40))
      if (!m) { i += 2; continue }
      const [all, word, num] = m
      i += all.length
      const value = num === undefined ? undefined : Number(num)
      if (skipWords.includes(word)) { if (skipDepth < 0) skipDepth = depth; continue }
      if (skipDepth >= 0) continue
      switch (word) {
        case 'par': flush(); break
        case 'line': paragraph += '<br>'; break
        case 'tab': paragraph += '&emsp;'; break
        case 'b': state.b = value !== 0; break
        case 'i': state.i = value !== 0; break
        case 'ul': state.u = value !== 0; break
        case 'ulnone': state.u = false; break
        case 'fs': state.fs = value ?? 24; break
        case 'plain': state = { ...state, b: false, i: false, u: false, fs: 24 }; break
        case 'uc': state.uc = value ?? 1; break
        case 'u': { let code = value ?? 63; if (code < 0) code += 65536; text(String.fromCharCode(code)); pending = state.uc; break }
        case 'page': flush(); out += '<div style="break-after:page"></div>'; break
        case 'emdash': text('—'); break
        case 'endash': text('–'); break
        case 'bullet': text('•'); break
        case 'lquote': text('‘'); break
        case 'rquote': text('’'); break
        case 'ldblquote': text('“'); break
        case 'rdblquote': text('”'); break
      }
      continue
    }
    if (c === '\r' || c === '\n') { i++; continue }
    let j = i
    while (j < rtf.length && !'\\{}\r\n'.includes(rtf[j])) j++
    text(rtf.slice(i, j)); i = j
  }
  if (paragraph) flush()
  return out
}

/** OpenDocument text → HTML: headings, paragraphs, bold/italic spans, spaces, tabs and line breaks. */
export function odtToHtml(data: Uint8Array): string {
  const files = unzipSync(data)
  const content = files['content.xml'] ? strFromU8(files['content.xml']) : ''
  const styles = new Map<string, { b: boolean; i: boolean }>()
  for (const m of content.matchAll(/<style:style style:name="([^"]+)"[^>]*>([\s\S]*?)<\/style:style>/g)) {
    styles.set(m[1], { b: /fo:font-weight="bold"/.test(m[2]), i: /fo:font-style="italic"/.test(m[2]) })
  }
  const body = content.split('<office:text')[1] ?? ''
  const inline = (xml: string): string => xml
    .replace(/<text:s(?: text:c="(\d+)")?\/>/g, (_, n) => '&nbsp;'.repeat(Number(n ?? 1)))
    .replace(/<text:tab\/>/g, '&emsp;').replace(/<text:line-break\/>/g, '<br>')
    .replace(/<text:span text:style-name="([^"]+)"[^>]*>([\s\S]*?)<\/text:span>/g, (_, name, inner) => {
      const s = styles.get(name); let t = inline(inner)
      if (s?.b) t = `<b>${t}</b>`; if (s?.i) t = `<i>${t}</i>`
      return t
    })
    .replace(/<(?!\/?(b|i|br)\b)[^>]+>/g, '')
  let html = ''
  for (const m of body.matchAll(/<text:(h|p)\b([^>]*?)(?:\/>|>([\s\S]*?)<\/text:\1>)/g)) {
    const level = /text:outline-level="(\d)"/.exec(m[2])?.[1] ?? '1'
    html += m[1] === 'h' ? `<h${level}>${inline(m[3] ?? '')}</h${level}>` : `<p>${inline(m[3] ?? '') || '&nbsp;'}</p>`
  }
  return html
}

/** The document as a printable web page; `base` is the folder for relative pictures of web pages. */
export async function documentToHtml(path: string): Promise<string> {
  const kind = extname(path).slice(1).toLowerCase()
  let body: string
  switch (kind) {
    case 'docx': body = (await mammoth.convertToHtml({ path })).value; break
    case 'txt': body = `<pre>${escape(await fs.readFile(path, 'utf8'))}</pre>`; break
    case 'md': case 'markdown': body = await marked.parse(await fs.readFile(path, 'utf8')); break
    case 'rtf': body = rtfToHtml(await fs.readFile(path, 'latin1')); break
    case 'odt': body = odtToHtml(await fs.readFile(path)); break
    case 'html': case 'htm': {
      const html = await fs.readFile(path, 'utf8')
      return html.replace(/<head(\s[^>]*)?>/i, (h) => `${h}<style>${pageStyle}</style>`) || html
    }
    default: throw new Error('Choose a Word, text, web page, Markdown, RTF or OpenDocument file.')
  }
  return `<!doctype html><html><head><meta charset="utf-8"><style>${pageStyle}</style></head><body>${body}</body></html>`
}
