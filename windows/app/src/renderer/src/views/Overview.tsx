// Overview: drop any file and WizLab opens the right tool; recent files from History (OverviewView).
import { useEffect, useMemo, useState } from 'react'
import { addImagesToInbox, app, navigate, useStore } from '../store'
import { basename, kindOf, wiz } from '../api'
import { Card, DropArea, LockNote, ToolIcon } from '../ui'
import { Icon } from '../icons'
import { gifLoad } from './VideoGif'
import { pdfAdd } from './pdf/model'

/** Routes one kind of file per drop, as the Mac app does. */
export function routeFiles(paths: string[], setMessage: (m: string | null) => void): void {
  const accepted = paths.filter((p) => kindOf(p) !== null)
  const kind = accepted.length ? kindOf(accepted[0]) : null
  if (!kind) { setMessage('Choose PDF, image or video files.'); return }
  if (accepted.length !== paths.length || !accepted.every((p) => kindOf(p) === kind)) { setMessage('Drop one file type at a time: PDFs, images, or a video.'); return }
  if (kind === 'video' && accepted.length > 1) { setMessage('Choose one video at a time for Video to GIF.'); return }
  setMessage(null)
  if (kind === 'pdf') { void pdfAdd(accepted); navigate('pdf') }
  else if (kind === 'image') { addImagesToInbox(accepted); app.set({ selectedImage: accepted[0] }); navigate('image') }
  else { void gifLoad(accepted[0]); navigate('gif') }
}

export function Overview() {
  const { history } = useStore(app)
  const [message, setMessage] = useState<string | null>(null)
  const [existing, setExisting] = useState<Set<string>>(new Set())
  const candidates = useMemo(() => {
    const seen = new Set<string>(), list: string[] = []
    for (const item of history) {
      for (const path of [item.output, item.input]) {
        if (path && kindOf(path) && !seen.has(path)) { seen.add(path); list.push(path) }
      }
      if (list.length > 20) break
    }
    return list
  }, [history])
  useEffect(() => {
    let live = true
    void wiz.files.info(candidates).then((infos) => { if (live) setExisting(new Set(infos.filter((i) => i.exists).map((i) => i.path))) })
    return () => { live = false }
  }, [candidates])
  // Like the Mac app: the saved result when it still exists, otherwise the original, at most five.
  const recent = useMemo(() => {
    const seen = new Set<string>(), list: string[] = []
    for (const item of history) {
      const path = item.output && existing.has(item.output) ? item.output : item.input
      if (existing.has(path) && kindOf(path) && !seen.has(path)) { seen.add(path); list.push(path) }
      if (list.length === 5) break
    }
    return list
  }, [history, existing])

  const choose = async () => { const paths = await wiz.dialog.open('any', true); if (paths.length) routeFiles(paths, setMessage) }
  const shortcut = (title: string, icon: string, destination: string) => (
    <button className="card shortcut hover-lift" onClick={() => navigate(destination)}><ToolIcon symbol={icon} />{title}</button>
  )
  return (
    <div className="scroll">
      <div className="page w1020" style={{ padding: 40, gap: 26 }}>
        <div className="col" style={{ gap: 8 }}>
          <h1 className="big-title">What are we making today?</h1>
          <span className="muted">Drop a file. Choose a tool. Get it done.</span>
        </div>
        <div style={{ padding: '16px 0' }}>
          <DropArea title="Drop your files here" detail="PDFs · Images · Videos" symbol="square.and.arrow.down" button="Choose files" onChoose={choose} onAdd={(p) => routeFiles(p, setMessage)} />
        </div>
        {message && <span className="caption">{message}</span>}
        <div className="shortcuts">
          {shortcut('PDF Tools', 'doc.richtext', 'pdf')}
          {shortcut('Image Tools', 'photo.stack', 'image')}
          {shortcut('Media Downloader', 'arrow.down.circle', 'downloader')}
        </div>
        <div className="col" style={{ gap: 14, paddingTop: 10 }}>
          <div className="row">
            <span className="headline">Recent files</span>
            <span className="spacer" />
            <button className="btn plain icon" onClick={() => navigate('history')} data-tip="View history" aria-label="View history"><Icon name="clock.arrow.circlepath" /></button>
          </div>
          {recent.length === 0 && <span className="muted" style={{ padding: '12px 0' }}>Files you work on will appear here.</span>}
          {recent.map((path) => (
            <Card key={path} className="hover-lift" style={{ padding: 0 }}>
              <button className="recent plain" style={{ border: 0, background: 'transparent' }} onClick={() => routeFiles([path], setMessage)} data-tip={`Open ${basename(path)}`}>
                <Icon name={kindOf(path) === 'pdf' ? 'doc.text' : kindOf(path) === 'video' ? 'film' : 'photo'} size={17} />
                <span className="ellipsis" style={{ flex: 1 }}>{basename(path)}</span>
                <Icon name="arrow.up.right" size={12} />
              </button>
            </Card>
          ))}
        </div>
        <LockNote text="Your files stay on your PC" />
      </div>
    </div>
  )
}
