// The window: a narrow sidebar, a toolbar with the breadcrumb, and the current tool (UtilityView in the Mac app).
import { useEffect, useLayoutEffect } from 'react'
import { accentFor } from '@shared/theme'
import { app, navigate, pageTitle, sectionOf, useStore } from './store'
import { Icon } from './icons'
import { DialogHost, TooltipLayer } from './ui'
import { wiz } from './api'
import logo from './assets/icon.png'
import { Overview } from './views/Overview'
import { ImageHub } from './views/ImageHub'
import { Settings } from './views/Settings'
import { History } from './views/History'
import { Downloader } from './views/Downloader'
import { Splitter } from './views/Splitter'
import { VideoGif } from './views/VideoGif'
import { Converter } from './views/Converter'
import { Compressor } from './views/Compressor'
import { Enhancer } from './views/Enhancer'
import { Workspace } from './views/pdf/Workspace'

function useTheme() {
  const { settings, dark } = useStore(app)
  const isDark = settings.appearance === 'Dark' || (settings.appearance === 'System' && dark)
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = isDark ? 'dark' : 'light'
    document.documentElement.style.setProperty('--accent', accentFor(settings.accentHex, isDark))
  }, [isDark, settings.accentHex])
}

function NavButton({ id, title, icon }: { id: string; title: string; icon: string }) {
  const state = useStore(app)
  const on = sectionOf(state) === id
  return (
    <button className={`nav-button${on ? ' on' : ''}`} onClick={() => navigate(id)} data-tip={title} data-tip-side="right" aria-label={title} aria-current={on ? 'page' : undefined}>
      <Icon name={icon} size={19} />
    </button>
  )
}

function Toolbar() {
  const state = useStore(app)
  const section = sectionOf(state)
  return (
    <header className="toolbar">
      {section !== state.selected && (
        <>
          <button className="btn plain icon" onClick={() => navigate(section)} data-tip="Back to tools" aria-label="Back to tools"><Icon name="chevron.left" size={15} /></button>
          <span className="crumb">{section === 'pdf' ? 'PDF Tools' : 'Image Tools'}</span>
          <Icon name="chevron.right" size={10} className="tertiary" />
        </>
      )}
      <span className="title">{pageTitle(state)}</span>
      <span className="spacer" />
      <button className="btn plain icon" onClick={() => void wiz.shell.open(state.settings.outputFolder)} data-tip={`Open output folder · ${state.settings.outputFolder}`} aria-label="Open output folder"><Icon name="folder" size={16} /></button>
      <button className="btn plain icon" onClick={() => navigate('settings')} data-tip="Workspace settings" aria-label="Workspace settings"><Icon name="slider.horizontal.3" size={16} /></button>
    </header>
  )
}

function Page() {
  const { selected } = useStore(app)
  switch (selected) {
    case 'home': return <Overview />
    case 'pdf': return <Workspace />
    case 'image': return <ImageHub />
    case 'splitter': return <Splitter />
    case 'compressor': return <Compressor />
    case 'downloader': return <Downloader />
    case 'enhance': return <Enhancer />
    case 'raw': return <Converter />
    case 'gif': return <VideoGif />
    case 'history': return <History />
    default: return <Settings />
  }
}

export function App() {
  useTheme()
  const state = useStore(app)
  const section = sectionOf(state)
  useEffect(() => { document.title = state.selected === 'home' ? 'WizLab' : `${pageTitle(state)} · WizLab` }, [state])
  return (
    <div className="app">
      {!state.pdfFocus && (
        <aside className="sidebar">
          <div className="logo" data-tip={`WizLab ${state.version} · by Adzim`} data-tip-side="right"><img src={logo} alt="WizLab" /></div>
          <NavButton id="home" title="Overview" icon="house" />
          <NavButton id="pdf" title="PDF Tools" icon="doc.richtext" />
          <NavButton id="image" title="Image Tools" icon="photo.stack" />
          <NavButton id="downloader" title="Media Downloader" icon="arrow.down.circle" />
          <hr />
          <NavButton id="history" title="History" icon="clock.arrow.circlepath" />
          <NavButton id="settings" title="Settings" icon="slider.horizontal.3" />
        </aside>
      )}
      <main className="main">
        {!state.pdfFocus && section !== 'pdf' && <Toolbar />}
        <div className="content" key={state.selected}><Page /></div>
      </main>
      <TooltipLayer />
      <DialogHost />
    </div>
  )
}
