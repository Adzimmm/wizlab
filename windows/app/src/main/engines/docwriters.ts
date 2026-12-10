// Writers for PDF → document conversion: Word (.docx), OpenDocument (.odt), Rich Text, plain text, web page and Markdown.
// The text and its basic styles flow as paragraphs; page layout and pictures are not carried over (as on the Mac).
import { Document, HeadingLevel, Packer, PageBreak, Paragraph, TextRun } from 'docx'
import { strToU8, zipSync } from 'fflate'
import type { ConvertTextTarget, DocBlock, DocRun } from '../../shared/types'

const xml = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
const runsOf = (b: DocBlock): DocRun[] => b.runs ?? []
const plain = (b: DocBlock) => runsOf(b).map((r) => r.text).join('')

async function docx(blocks: DocBlock[]): Promise<Uint8Array> {
  const children = blocks.map((b) => {
    if (b.kind === 'pagebreak') return new Paragraph({ children: [new PageBreak()] })
    const runs = runsOf(b).map((r) => new TextRun({ text: r.text, bold: r.bold, italics: r.italic, size: r.size ? Math.round(r.size * 2) : undefined }))
    return new Paragraph({ heading: b.kind === 'heading' ? (b.level === 1 ? HeadingLevel.HEADING_1 : HeadingLevel.HEADING_2) : undefined, children: runs })
  })
  const document = new Document({ creator: 'WizLab', sections: [{ children }] })
  return new Uint8Array(await Packer.toBuffer(document))
}

function odt(blocks: DocBlock[]): Uint8Array {
  const styles = new Map<string, string>()
  const style = (r: DocRun) => {
    const key = `${r.bold ? 'b' : ''}${r.italic ? 'i' : ''}${r.size ? Math.round(r.size) : ''}`
    if (!key) return ''
    if (!styles.has(key)) styles.set(key, `T${styles.size + 1}`)
    return styles.get(key)!
  }
  let body = ''
  let breakNext = false
  for (const b of blocks) {
    if (b.kind === 'pagebreak') { breakNext = true; continue }
    const spans = runsOf(b).map((r) => {
      const s = style(r)
      return s ? `<text:span text:style-name="${s}">${xml(r.text)}</text:span>` : xml(r.text)
    }).join('')
    const paragraphStyle = breakNext ? ' text:style-name="PageBreak"' : ''
    body += b.kind === 'heading' ? `<text:h text:outline-level="${b.level ?? 1}"${paragraphStyle}>${spans}</text:h>` : `<text:p${paragraphStyle}>${spans}</text:p>`
    breakNext = false
  }
  const automatic = [...styles.entries()].map(([key, nameOf]) => {
    const size = key.match(/\d+/)?.[0]
    return `<style:style style:name="${nameOf}" style:family="text"><style:text-properties${key.includes('b') ? ' fo:font-weight="bold"' : ''}${key.includes('i') ? ' fo:font-style="italic"' : ''}${size ? ` fo:font-size="${size}pt"` : ''}/></style:style>`
  }).join('')
  const ns = 'xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"'
  const content = `<?xml version="1.0" encoding="UTF-8"?><office:document-content ${ns} office:version="1.3"><office:automatic-styles><style:style style:name="PageBreak" style:family="paragraph"><style:paragraph-properties fo:break-before="page"/></style:style>${automatic}</office:automatic-styles><office:body><office:text>${body}</office:text></office:body></office:document-content>`
  const manifest = '<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.text"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/></manifest:manifest>'
  return zipSync({
    mimetype: [strToU8('application/vnd.oasis.opendocument.text'), { level: 0 }],
    'content.xml': strToU8(content),
    'META-INF/manifest.xml': strToU8(manifest)
  })
}

function rtfText(s: string): string {
  let out = ''
  for (const ch of s) {
    const code = ch.codePointAt(0)!
    if (ch === '\\' || ch === '{' || ch === '}') out += '\\' + ch
    else if (ch === '\t') out += '\\tab '
    else if (code < 128) out += ch
    else if (code < 0x10000) out += `\\u${code > 32767 ? code - 65536 : code}?`
    else {
      const high = 0xd800 + ((code - 0x10000) >> 10), low = 0xdc00 + ((code - 0x10000) & 0x3ff)
      out += `\\u${high - 65536}?\\u${low - 65536}?`
    }
  }
  return out
}

function rtf(blocks: DocBlock[]): Uint8Array {
  let body = ''
  for (const b of blocks) {
    if (b.kind === 'pagebreak') { body += '\\page\n'; continue }
    body += '\\pard ' + runsOf(b).map((r) => {
      const size = r.size ? `\\fs${Math.round(r.size * 2)} ` : b.kind === 'heading' ? '\\fs32 ' : ''
      return `{${r.bold || b.kind === 'heading' ? '\\b ' : ''}${r.italic ? '\\i ' : ''}${size}${rtfText(r.text)}}`
    }).join('') + '\\par\n'
  }
  return strToU8(`{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss Segoe UI;}}\\f0\\fs22\n${body}}`)
}

function html(blocks: DocBlock[], title: string): Uint8Array {
  const body = blocks.map((b) => {
    if (b.kind === 'pagebreak') return '<hr>'
    const inner = runsOf(b).map((r) => {
      let t = xml(r.text)
      if (r.bold) t = `<strong>${t}</strong>`
      if (r.italic) t = `<em>${t}</em>`
      return r.size && b.kind !== 'heading' ? `<span style="font-size:${Math.round(r.size)}pt">${t}</span>` : t
    }).join('')
    return b.kind === 'heading' ? `<h${b.level ?? 1}>${inner}</h${b.level ?? 1}>` : `<p>${inner}</p>`
  }).join('\n')
  return strToU8(`<!doctype html>\n<html><head><meta charset="utf-8"><title>${xml(title)}</title></head><body>\n${body}\n</body></html>\n`)
}

function markdown(blocks: DocBlock[]): Uint8Array {
  const escape = (s: string) => s.replace(/([\\`*_[\]#])/g, '\\$1')
  return strToU8(blocks.map((b) => {
    if (b.kind === 'pagebreak') return '---'
    if (b.kind === 'heading') return '#'.repeat(b.level ?? 1) + ' ' + escape(plain(b))
    return runsOf(b).map((r) => {
      const t = escape(r.text)
      if (!t.trim()) return t
      return r.bold && r.italic ? `***${t}***` : r.bold ? `**${t}**` : r.italic ? `_${t}_` : t
    }).join('')
  }).join('\n\n') + '\n')
}

function text(blocks: DocBlock[]): Uint8Array {
  return strToU8(blocks.filter((b) => b.kind !== 'pagebreak').map(plain).join('\n\n') + '\n')
}

export async function writeDocument(blocks: DocBlock[], target: ConvertTextTarget, title: string): Promise<Uint8Array> {
  switch (target) {
    case 'docx': return docx(blocks)
    case 'odt': return odt(blocks)
    case 'rtf': return rtf(blocks)
    case 'html': return html(blocks, title)
    case 'md': return markdown(blocks)
    case 'txt': return text(blocks)
  }
}
