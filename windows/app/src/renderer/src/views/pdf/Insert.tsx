// Edit → Insert: text box, image or signature, draw a signature, Palang IC and Redact (the Mac Insert tab).
import { useState } from 'react'
import { useStore, ask } from '../../store'
import { basename, wiz } from '../../api'
import { Icon } from '../../icons'
import { Range, Segmented, Select, Toggle } from '../../ui'
import { annotate } from './Annotate'
import { ColorGridPicker, type RGBA } from './ColorPicker'
import { edit, indices, pdf } from './model'
import { insertState } from './insertState'
import { applyLine, cancelLine, type LineFamily, type LineStyle } from './editText'
import { redactDocument, stampPalangIC, stampText, textFonts, type TextFamily } from './insertEngine'
import { app, updateSettings } from '../../store'

export function InsertBar() {
  const a = useStore(annotate)
  const button = (title: string, icon: string, active: boolean, action: () => void) => (
    <button className={`sub-tool${active ? ' on' : ''}`} onClick={action} data-tip={title} aria-label={title} aria-pressed={active}><Icon name={icon} size={17} /></button>
  )
  const chooseImage = async () => {
    const [path] = await wiz.dialog.open('images', false)
    if (!path) return
    const [image] = await wiz.images.forPdf([path])
    insertState.set({ image: { ...image, name: basename(path) } })
    annotate.set({ tool: 'image', selected: null })
  }
  return (
    <div className="edit-bar">
      {button('Text box — click on the page and type', 'textformat', a.tool === 'text', () => annotate.set({ tool: 'text', selected: null }))}
      {button('Image or signature… — then click where it goes', 'photo.badge.plus', a.tool === 'image', () => void chooseImage())}
      {button('Draw signature', 'signature', a.tool === 'pen', () => annotate.set({ tool: 'pen', selected: null }))}
      <span className="vr" />
      {button('Palang IC watermark', 'person.text.rectangle', false, () => annotate.set({ tool: 'select' }))}
      {button('Redact — select the text to remove', 'rectangle.inset.filled', a.tool === 'redact', () => annotate.set({ tool: 'redact', selected: null }))}
    </div>
  )
}

const hex = (c: [number, number, number]): RGBA => ({ r: c[0], g: c[1], b: c[2], a: 1 })

export function InsertPanel() {
  const ins = useStore(insertState)
  const a = useStore(annotate)
  const s = useStore(pdf)
  const { settings } = useStore(app)
  const [colorOpen, setColorOpen] = useState(false)
  const st = ins.style
  const setStyle = (patch: Partial<typeof st>) => insertState.set({ style: { ...st, ...patch } })
  const stamp = ins.stamp
  const setStamp = (patch: Partial<typeof stamp>) => insertState.set({ stamp: { ...stamp, ...patch } })
  const applyStamp = () => void edit((doc) => stampPalangIC(doc, ins.stampAll ? Array.from({ length: s.count }, (_, i) => i) : indices(), stamp), 'Palang IC applied. Save to export a new copy.')
  const redact = async () => {
    const choice = await ask('Redact selected text?', 'All pages become images. Selected text is removed from the exported copy, along with all selectable text and annotations. Undo remains available in this workspace.',
      [{ label: 'Redact and rasterize copy', role: 'destructive' }, { label: 'Cancel', role: 'cancel' }])
    if (choice !== 0 || !s.bytes) return
    const areas = ins.redactions
    await edit(async (doc) => {
      const flat = await (await import('pdf-lib')).PDFDocument.load(await redactDocument(s.bytes!, areas))
      for (let i = doc.getPageCount() - 1; i >= 0; i--) doc.removePage(i)
      for (const p of await doc.copyPages(flat, flat.getPageIndices())) doc.addPage(p)
    }, 'Redacted. Every page is now a picture; save to export the copy.')
    insertState.set({ redactions: [] }); annotate.set({ tool: 'select' })
  }
  return (
    <aside className="pdf-side">
      <h3>Insert</h3>
      <span className="caption">{a.tool === 'text' ? 'Click on the page and type. Enter adds the text, Shift+Enter starts a new line, Esc cancels.'
        : a.tool === 'image' ? `Click where ${ins.image?.name ?? 'the picture'} goes.` : a.tool === 'redact' ? 'Drag across the text to remove, then press Redact.'
          : a.tool === 'pen' ? 'Sign with the mouse, pen or touchpad. Each stroke is kept.' : 'Choose what to add from the bar above.'}</span>
      <span className="headline">Text Styles</span>
      <div className="row">
        <Select hideLabel label="Font" value={st.family} options={(Object.keys(textFonts) as TextFamily[]).map((f) => ({ value: f, label: f === 'Times' ? 'Times New Roman' : f === 'Courier' ? 'Courier New' : 'Arial (Helvetica)' }))} onChange={(v) => setStyle({ family: v })} />
        <input className="field" type="number" min={4} max={200} style={{ width: 64 }} value={st.size} aria-label="Font size" onChange={(e) => setStyle({ size: Math.max(4, Math.min(200, Number(e.target.value) || 12)) })} />
      </div>
      <div className="row" style={{ gap: 8 }}>
        {([['bold', 'Bold', st.bold], ['italic', 'Italic', st.italic], ['underline', 'Underline', st.underline], ['strikethrough', 'Strikethrough', st.strike]] as const).map(([icon, title, on]) => (
          <button key={icon} className={`sub-tool${on ? ' on' : ''}`} aria-pressed={on} aria-label={title} data-tip={title}
            onClick={() => setStyle(icon === 'bold' ? { bold: !st.bold } : icon === 'italic' ? { italic: !st.italic } : icon === 'underline' ? { underline: !st.underline } : { strike: !st.strike })}><Icon name={icon} size={16} /></button>
        ))}
      </div>
      <Segmented label="Alignment" value={st.align} onChange={(v) => setStyle({ align: v })} options={[{ value: 0, label: 'Left' }, { value: 1, label: 'Centre' }, { value: 2, label: 'Right' }]} />
      <button className="btn" style={{ alignSelf: 'flex-start' }} onClick={() => setColorOpen(!colorOpen)}><span className="swatch-dot" style={{ width: 16, height: 16, '--c': `rgb(${st.color.map((c) => Math.round(c * 255)).join(',')})` } as React.CSSProperties} />Text colour</button>
      {colorOpen && <ColorGridPicker color={{ ...hex(st.color), a: st.opacity }} onChange={(c) => setStyle({ color: [c.r, c.g, c.b], opacity: c.a })} saved={settings.savedColors} onSaved={(v) => void updateSettings({ savedColors: v })} />}
      <span className="caption">Text boxes use the standard PDF fonts, so they work in every PDF reader. Letters outside Western European alphabets are not supported in this version.</span>
      <hr className="divider" />
      <span className="headline">Palang IC</span>
      <input className="field" placeholder="Purpose" value={stamp.purpose} onChange={(e) => setStamp({ purpose: e.target.value })} aria-label="Purpose" />
      <input className="field" placeholder="Recipient / organization" value={stamp.recipient} onChange={(e) => setStamp({ recipient: e.target.value })} aria-label="Recipient" />
      <input className="field" placeholder="Date (optional)" value={stamp.date} onChange={(e) => setStamp({ date: e.target.value })} aria-label="Date" />
      {([['Horizontal', 'x', 0.1, 0.9, 0.01], ['Vertical', 'y', 0.1, 0.9, 0.01], ['Angle', 'angle', -80, 80, 1], ['Size', 'size', 8, 48, 1], ['Opacity', 'opacity', 0.15, 1, 0.05]] as const).map(([label, key, min, max, step]) => (
        <div key={key} className="row"><span style={{ width: 70 }}>{label}</span><Range label={label} value={stamp[key]} min={min} max={max} step={step} onChange={(v) => setStamp({ [key]: v })} /></div>
      ))}
      <Toggle label="All pages (off: selected pages)" checked={ins.stampAll} onChange={(v) => insertState.set({ stampAll: v })} />
      <span className="caption" style={{ color: `rgb(${stamp.color.map((c) => Math.round(c * 255)).join(',')})`, fontWeight: 700 }}>{stampText(stamp) || ' '}</span>
      <button className="primary" disabled={s.busy || !stampText(stamp)} onClick={applyStamp}>Apply Palang IC</button>
      <hr className="divider" />
      <span className="headline">Redact</span>
      <span className="caption">{ins.redactions.length ? `${ins.redactions.length} area${ins.redactions.length === 1 ? '' : 's'} marked.` : 'Choose Redact in the bar, then drag across text.'}</span>
      <div className="row">
        <button className="btn destructive" disabled={!ins.redactions.length || s.busy} onClick={() => void redact()}>Redact and rasterize copy</button>
        {ins.redactions.length > 0 && <button className="btn" onClick={() => insertState.set({ redactions: [] })}>Clear</button>}
      </div>
    </aside>
  )
}

export function EditTextPanel() {
  const ins = useStore(insertState)
  const { settings } = useStore(app)
  const [colorOpen, setColorOpen] = useState(false)
  const line = ins.line, st = ins.lineStyle
  // Buttons and menus hand the keyboard back to the line, so Enter still applies; the size field keeps it while typing.
  const refocus = () => requestAnimationFrame(() => document.querySelector<HTMLInputElement>('.line-editor')?.focus())
  const setStyle = (patch: Partial<LineStyle>, focus = true) => { insertState.set({ lineStyle: { ...st, ...patch } }); if (focus) refocus() }
  const ownName = line ? line.picked.font.replace(/^[A-Z]{6}\+/, '') || 'PDF font' : 'PDF font'
  return (
    <aside className="pdf-side">
      <h3>Edit Text</h3>
      <span className="caption">{line ? 'Type over the line, change its style below, then press Enter or Apply. Esc cancels.' : 'Click a line on the page to edit its text and style.'}</span>
      <span className="headline">Text Styles</span>
      <fieldset className="plain-fieldset" disabled={!line} aria-label="Text Styles">
        <div className="row">
          <Select<LineFamily> hideLabel label="Line font" value={st.family}
            options={[{ value: 'Original', label: `Original · ${ownName}` }, ...(Object.keys(textFonts) as TextFamily[]).map((f) => ({ value: f as LineFamily, label: f === 'Times' ? 'Times New Roman' : f === 'Courier' ? 'Courier New' : 'Arial (Helvetica)' }))]}
            onChange={(v) => setStyle({ family: v })} />
          <input className="field" type="number" min={4} max={200} step={0.5} style={{ width: 64 }} value={st.size} aria-label="Line font size"
            onChange={(e) => setStyle({ size: Math.max(4, Math.min(200, Number(e.target.value) || st.size)) }, false)}
            onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); applyLine() } }} />
        </div>
        <div className="row" style={{ gap: 8 }}>
          {([['bold', 'Bold', st.bold], ['italic', 'Italic', st.italic], ['underline', 'Underline', st.underline], ['strikethrough', 'Strikethrough', st.strike]] as const).map(([icon, title, on]) => (
            <button key={icon} className={`sub-tool${on ? ' on' : ''}`} aria-pressed={on} aria-label={`Line ${title}`} data-tip={title}
              onClick={() => setStyle(icon === 'bold' ? { bold: !st.bold } : icon === 'italic' ? { italic: !st.italic } : icon === 'underline' ? { underline: !st.underline } : { strike: !st.strike })}><Icon name={icon} size={16} /></button>
          ))}
        </div>
        <button className="btn" style={{ alignSelf: 'flex-start' }} onClick={() => setColorOpen(!colorOpen)}><span className="swatch-dot" style={{ width: 16, height: 16, '--c': `rgb(${st.color.map((c) => Math.round(c * 255)).join(',')})` } as React.CSSProperties} />Text colour</button>
        {colorOpen && <ColorGridPicker color={hex(st.color)} onChange={(c) => setStyle({ color: [c.r, c.g, c.b] })} saved={settings.savedColors} onSaved={(v) => void updateSettings({ savedColors: v })} />}
        <div className="row" style={{ gap: 8 }}>
          <button className="btn primary-fill" onClick={applyLine}>Apply</button>
          <button className="btn" onClick={cancelLine}>Cancel</button>
        </div>
      </fieldset>
      <span className="caption">"Original" keeps the PDF's own font; size and colour change in that font. Choosing another font, or Bold / Italic, writes the line again in a standard font in the same place. So does a typed letter that the PDF's font does not have.</span>
      <span className="caption">Lines inside forms (PDFs saved by Word, Canva or the Mac) are opened onto the page first, so they keep their look. Text inside pictures and scans is not edited in this version.</span>
    </aside>
  )
}
