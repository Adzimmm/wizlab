// Colour picker (ColorGridPicker): a hue × lightness grid, greys, opacity, Hex or RGB fields and saved colours.
import { useEffect, useState } from 'react'
import { Icon } from '../../icons'

export interface RGBA { r: number; g: number; b: number; a: number }
const hues = [80, 110, 145, 170, 190, 205, 220, 235, 248, 262, 275, 290, 320, 340, 355, 15, 32, 48]
const lightness = [0.96, 0.91, 0.84, 0.76, 0.67, 0.58, 0.49, 0.41, 0.33, 0.25, 0.16]

export function hsl(h: number, s: number, l: number): RGBA {
  const c = (1 - Math.abs(2 * l - 1)) * s, hp = h / 60, x = c * (1 - Math.abs((hp % 2) - 1)), m = l - c / 2
  const [r, g, b] = hp < 1 ? [c, x, 0] : hp < 2 ? [x, c, 0] : hp < 3 ? [0, c, x] : hp < 4 ? [0, x, c] : hp < 5 ? [x, 0, c] : [c, 0, x]
  return { r: r + m, g: g + m, b: b + m, a: 1 }
}
const byte = (v: number) => Math.round(Math.max(0, Math.min(1, v)) * 255)
export const hex = (c: RGBA, alpha = false) => {
  const base = '#' + [c.r, c.g, c.b].map((v) => byte(v).toString(16).padStart(2, '0')).join('').toUpperCase()
  return alpha && c.a < 0.995 ? `${base} · ${Math.round(c.a * 100)}%` : base
}
export const css = (c: RGBA) => `rgba(${byte(c.r)}, ${byte(c.g)}, ${byte(c.b)}, ${c.a})`
export function parseHex(text: string): RGBA | null {
  let s = text.trim().toUpperCase()
  if (s.startsWith('#')) s = s.slice(1)
  if (!/^[0-9A-F]{6}([0-9A-F]{2})?$/.test(s)) return null
  const v = (i: number) => parseInt(s.slice(i, i + 2), 16) / 255
  return { r: v(0), g: v(2), b: v(4), a: s.length === 8 ? v(6) : 1 }
}
export const storeValue = (c: RGBA) => hex(c) + byte(c.a).toString(16).padStart(2, '0').toUpperCase()
export const parseSaved = (saved: string) => saved.split(',').map(parseHex).filter((c): c is RGBA => c !== null)
const same = (a: RGBA, b: RGBA) => Math.abs(a.r - b.r) < 0.01 && Math.abs(a.g - b.g) < 0.01 && Math.abs(a.b - b.b) < 0.01

export function Swatch({ color, size = 24 }: { color: RGBA; size?: number }) {
  return <span className="swatch-dot" style={{ width: size, height: size, '--c': css(color) } as React.CSSProperties} />
}

export function ColorGridPicker({ color, onChange, saved, onSaved }: { color: RGBA; onChange: (c: RGBA) => void; saved: string; onSaved: (s: string) => void }) {
  const [format, setFormat] = useState<'hex' | 'rgb'>('hex')
  const [hexText, setHexText] = useState(hex(color))
  const [rgbText, setRgbText] = useState([byte(color.r), byte(color.g), byte(color.b)].map(String))
  const [opacityText, setOpacityText] = useState(String(Math.round(color.a * 100)))
  useEffect(() => { setHexText(hex(color)); setRgbText([byte(color.r), byte(color.g), byte(color.b)].map(String)); setOpacityText(String(Math.round(color.a * 100))) }, [color])
  const pick = (c: RGBA) => onChange({ ...c, a: color.a })
  const savedColors = parseSaved(saved)
  const cell = (c: RGBA, key: string) => (
    <button key={key} className={`grid-cell${same(c, color) ? ' on' : ''}`} style={{ background: css(c) }} onClick={() => pick(c)} aria-label={hex(c)} />
  )
  return (
    <div className="color-picker">
      <div className="color-grid" role="group" aria-label="Colour palette">
        {lightness.map((l, row) => <div key={row} className="grid-row">{hues.map((h, col) => cell(hsl(h, 0.72, l), `${row}-${col}`))}</div>)}
        <div className="grid-row grays">{Array.from({ length: 12 }, (_, i) => { const v = 1 - i / 11; return cell({ r: v, g: v, b: v, a: 1 }, `g${i}`) })}</div>
      </div>
      <strong>Opacity</strong>
      <input className="opacity-track" type="range" min={0} max={1} step={0.01} value={color.a} aria-label="Opacity"
        style={{ '--c': hex(color) } as React.CSSProperties} onChange={(e) => onChange({ ...color, a: Number(e.target.value) })} />
      <div className="row" style={{ gap: 8 }}>
        <select className="field" style={{ width: 78, minWidth: 0 }} value={format} onChange={(e) => setFormat(e.target.value as 'hex' | 'rgb')} aria-label="Format"><option value="hex">Hex</option><option value="rgb">RGB</option></select>
        <div className="color-fields">
          <Swatch color={color} size={18} />
          {format === 'hex' ? (
            <input value={hexText} aria-label="Hex colour" onChange={(e) => setHexText(e.target.value)} onKeyDown={(e) => { if (e.key === 'Enter') { const c = parseHex(hexText); if (c) onChange({ ...c, a: hexText.replace('#', '').length === 8 ? c.a : color.a }) } }} style={{ fontFamily: 'Consolas, ui-monospace, monospace', flex: 1 }} />
          ) : rgbText.map((v, i) => (
            <input key={i} value={v} style={{ width: 32 }} aria-label={['Red', 'Green', 'Blue'][i]} onChange={(e) => setRgbText(rgbText.map((x, k) => (k === i ? e.target.value : x)))}
              onKeyDown={(e) => { if (e.key === 'Enter') { const [r, g, b] = rgbText.map((x) => Math.max(0, Math.min(255, Number(x) || 0)) / 255); onChange({ r, g, b, a: color.a }) } }} />
          ))}
          <span className="vr" />
          <input value={opacityText} style={{ width: 32, textAlign: 'right' }} aria-label="Opacity percent" onChange={(e) => setOpacityText(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Enter') onChange({ ...color, a: Math.max(0, Math.min(100, Number(opacityText) || 0)) / 100 }) }} />
          <span className="muted">%</span>
        </div>
      </div>
      <div className="row"><strong>Saved</strong><span className="spacer" /><button className="btn link" onClick={() => onSaved([...saved.split(',').filter(Boolean), storeValue(color)].slice(-45).join(','))} data-tip="Save the current colour"><Icon name="plus" size={13} />Add</button></div>
      {savedColors.length === 0 ? <span className="caption">Colours you add appear here.</span> : (
        <div className="saved-grid">
          {savedColors.map((c, i) => (
            <button key={i} className={`saved-cell${same(c, color) && Math.abs(c.a - color.a) < 0.01 ? ' on' : ''}`} onClick={() => onChange(c)} aria-label={`Saved colour ${hex(c, true)}`}
              onContextMenu={(e) => { e.preventDefault(); onSaved(saved.split(',').filter(Boolean).filter((_, k) => k !== i).join(',')) }} data-tip="Right-click to remove">
              <Swatch color={c} size={26} />
            </button>
          ))}
        </div>
      )}
    </div>
  )
}
