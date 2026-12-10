// Settings: appearance, accent, output folder and naming, default compression (SettingsView).
import { accentPresets } from '@shared/theme'
import type { Appearance } from '@shared/types'
import { app, chooseOutputFolder, updateSettings, useStore } from '../store'
import { Card, Heading, LockNote, Range, Select, Toggle } from '../ui'
import { Icon } from '../icons'

function AppearanceOption({ name, symbol, darkPreview }: { name: Appearance; symbol: string; darkPreview: boolean }) {
  const { settings } = useStore(app)
  const on = settings.appearance === name
  const accent = 'var(--accent)'
  return (
    <button className={`appearance-option${on ? ' on' : ''}`} onClick={() => void updateSettings({ appearance: name })} aria-label={`${name} appearance`} aria-pressed={on}>
      <div className="mini-window" style={{ background: darkPreview ? '#202226' : '#fff' }} aria-hidden="true">
        <div className="mini-side" style={{ background: darkPreview ? '#292929' : '#f0f0f0' }}>
          <i style={{ background: accent }} /><i /><i />
        </div>
        <div className="mini-main">
          <i style={{ background: darkPreview ? 'rgba(255,255,255,0.6)' : 'rgba(0,0,0,0.3)' }} />
          <div><b style={{ background: `color-mix(in srgb, ${accent} 30%, transparent)` }} /><b style={{ background: `color-mix(in srgb, ${accent} 15%, transparent)` }} /></div>
        </div>
      </div>
      <div className="row" style={{ fontSize: 12, fontWeight: 500 }}>
        <Icon name={symbol} size={14} />{name}
        <span className="spacer" />
        <span style={{ color: on ? 'var(--accent)' : 'var(--secondary)', display: 'grid' }}><Icon name={on ? 'checkmark.circle.fill' : 'circle'} size={16} /></span>
      </div>
    </button>
  )
}

export function Settings() {
  const { settings, dark } = useStore(app)
  const isDark = settings.appearance === 'Dark' || (settings.appearance === 'System' && dark)
  return (
    <div className="scroll">
      <div className="page w920" style={{ gap: 26 }}>
        <Heading title="Settings" subtitle="Make WizLab look and work the way you like." icon="slider.horizontal.3" />
        <Card className="pad col" style={{ gap: 18 }}>
          <span className="headline">Appearance</span>
          <div className="appearance-options">
            <AppearanceOption name="Light" symbol="sun.max" darkPreview={false} />
            <AppearanceOption name="Dark" symbol="moon" darkPreview={true} />
            <AppearanceOption name="System" symbol="desktopcomputer" darkPreview={dark} />
          </div>
          <span style={{ fontWeight: 500 }}>Choose your accent</span>
          <div className="swatches">
            {accentPresets.map((p) => (
              <button key={p.light} className="swatch hover-lift" onClick={() => void updateSettings({ accentHex: p.light })} aria-label={`${p.name} accent`} aria-pressed={settings.accentHex === p.light}>
                <i style={{ background: isDark ? p.dark : p.light, color: isDark ? '#000' : '#fff' }}>{settings.accentHex === p.light && <Icon name="checkmark" size={13} strokeWidth={3} />}</i>
                {p.name}
              </button>
            ))}
          </div>
          <span className="caption">Accents become brighter in Dark mode and deeper in Light mode.</span>
        </Card>
        <Card className="pad col" style={{ gap: 18 }}>
          <span className="headline">Output Settings</span>
          <div className="row">
            <Icon name="folder" />
            <span className="ellipsis" style={{ flex: 1 }} data-tip={settings.outputFolder}>{settings.outputFolder}</span>
            <button className="btn" onClick={() => void chooseOutputFolder()}>Choose Folder…</button>
          </div>
          <label className="row">
            <span>Filename suffix</span>
            <input className="field" style={{ width: 190 }} placeholder="_WizLab" value={settings.outputSuffix} onChange={(e) => void updateSettings({ outputSuffix: e.target.value })} />
          </label>
          <Select label="Default image format" value={settings.defaultImageFormat} options={[{ value: 'PNG', label: 'PNG' }, { value: 'JPEG', label: 'JPEG' }]} onChange={(v) => void updateSettings({ defaultImageFormat: v })} />
          <Toggle label="Replace an existing file with the same name" checked={settings.replaceExisting} onChange={(v) => void updateSettings({ replaceExisting: v })} />
          <span className="caption">{settings.replaceExisting ? 'An existing output file with the same name will be replaced.' : 'A number is added when an output filename already exists.'}</span>
        </Card>
        <Card className="pad col" style={{ gap: 18 }}>
          <span className="headline">Default Compression Quality</span>
          <div className="row">
            <span>Image JPEG quality</span>
            <Range label="Image JPEG quality" value={settings.imageQuality} min={0.1} max={1} step={0.05} onChange={(v) => void updateSettings({ imageQuality: v })} />
            <span className="mono" style={{ width: 45, textAlign: 'right' }}>{Math.round(settings.imageQuality * 100)}%</span>
          </div>
          <Select label="PDF quality" value={settings.pdfScreen ? 'yes' : 'no'} options={[{ value: 'yes', label: 'Balanced · smaller' }, { value: 'no', label: 'Higher quality' }]} onChange={(v) => void updateSettings({ pdfScreen: v === 'yes' })} />
        </Card>
        <LockNote text="PDF and image processing stays on your PC. Media Downloader uses the internet to fetch videos." />
      </div>
    </div>
  )
}
