// History: recent results with search, filter, report export, show, repeat and remove (HistoryView).
import { useEffect, useMemo, useState } from 'react'
import type { HistoryEntry } from '@shared/types'
import { app, ask, navigate, useStore } from '../store'
import { basename, wiz } from '../api'
import { Card, Heading, Select } from '../ui'
import { Icon } from '../icons'
import { gifLoad } from './VideoGif'
import { compressorAdd, compressorStart } from './Compressor'
import { converterAdd, converterRun, converter } from './Converter'
import { splitterLoad } from './Splitter'
import { pdfAdd } from './pdf/model'

const repeatable = ['Video to GIF', 'Compress Images', 'Compress PDF', 'Image Converter', 'PDF Workspace', 'Image Splitter']

async function repeat(entry: HistoryEntry): Promise<void> {
  const input = entry.input
  const [info] = await wiz.files.info([input])
  if (!info?.exists) return
  switch (entry.tool) {
    case 'Video to GIF': void gifLoad(input, entry.settings); navigate('gif'); break
    case 'Compress Images': {
      app.set({ compressorCategory: 'Image' }); navigate('compressor')
      compressorAdd('Image', [input], true, { format: entry.settings?.format, edge: Number(entry.settings?.edge) })
      compressorStart('Image', Number(entry.settings?.quality) || app.get().settings.imageQuality)
      break
    }
    case 'Compress PDF': {
      app.set({ compressorCategory: 'PDF' }); navigate('compressor')
      compressorAdd('PDF', [input], true)
      compressorStart('PDF', app.get().settings.imageQuality, entry.settings?.screen === 'true')
      break
    }
    case 'Image Converter': {
      converterAdd([input], true)
      converter.set({ format: (entry.settings?.format as never) ?? converter.get().format, quality: Number(entry.settings?.quality) || converter.get().quality, edge: Number(entry.settings?.edge) || 0 })
      navigate('raw'); void converterRun()
      break
    }
    case 'PDF Workspace': {
      const output = entry.output && (await wiz.files.info([entry.output]))[0]?.exists ? entry.output : input
      void pdfAdd([output]); navigate('pdf'); break
    }
    case 'Image Splitter': void splitterLoad(input); navigate('splitter'); break
  }
}

export function History() {
  const { history } = useStore(app)
  const [search, setSearch] = useState('')
  const [filter, setFilter] = useState<'All' | 'Saved' | 'Attention'>('All')
  const [exists, setExists] = useState<Record<string, boolean>>({})
  useEffect(() => {
    const paths = [...new Set(history.flatMap((e) => [e.input, e.output ?? '']).filter(Boolean))]
    let live = true
    void wiz.files.info(paths).then((infos) => { if (live) setExists(Object.fromEntries(infos.map((i) => [i.path, i.exists]))) })
    return () => { live = false }
  }, [history])
  const visible = useMemo(() => history.filter((e) =>
    (filter === 'All' || (filter === 'Saved' ? e.output !== null : e.output === null)) &&
    (!search || `${e.tool} ${basename(e.input)} ${e.result}`.toLowerCase().includes(search.toLowerCase()))), [history, filter, search])
  const saved = history.filter((e) => e.output !== null).length
  const exportReport = () => void wiz.history.export('WizLab History', [['Date', 'Tool', 'Input', 'Output', 'Status', 'Before bytes', 'After bytes'],
    ...history.map((e) => [e.date, e.tool, e.input, e.output ?? '', e.result, String(e.before), String(e.after)])])
  const clear = async () => {
    const choice = await ask('Clear all history?', 'This removes the records. Your files stay in place.', [{ label: 'Clear History', role: 'destructive' }, { label: 'Cancel', role: 'cancel' }])
    if (choice === 0) { await wiz.history.clear(); app.set({ history: [] }) }
  }
  const remove = async (id: string) => { await wiz.history.remove(id); app.set((s) => ({ history: s.history.filter((e) => e.id !== id) })) }
  const date = (iso: string) => new Date(iso).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
  return (
    <div className="scroll">
      <div className="page w980" style={{ gap: 22 }}>
        <Heading title="History" subtitle="Your recent results, saved on this PC." icon="clock.arrow.circlepath" />
        <Card className="row" style={{ padding: 16, gap: 14 }}>
          <Icon name="magnifyingglass" className="muted" />
          <input className="field" style={{ flex: 1, border: 0, background: 'transparent' }} placeholder="Find a file or tool…" value={search} onChange={(e) => setSearch(e.target.value)} />
          {search && <button className="btn plain icon" onClick={() => setSearch('')} data-tip="Clear history search" aria-label="Clear history search"><Icon name="xmark" size={14} /></button>}
          <Select hideLabel label="Status" value={filter} options={[{ value: 'All', label: 'All' }, { value: 'Saved', label: 'Saved' }, { value: 'Attention', label: 'Needs attention' }]} onChange={setFilter} />
        </Card>
        <div className="row caption" style={{ gap: 18 }}>
          <span className="row" style={{ gap: 5, color: 'var(--green)' }}><Icon name="checkmark.circle" size={13} />{saved} saved</span>
          <span className="row" style={{ gap: 5 }}><Icon name="exclamationmark.circle" size={13} />{history.length - saved} need attention</span>
          <span className="spacer" />
          <span>Showing {visible.length}</span>
        </div>
        <div className="row">
          <span className="caption">{history.length} records</span>
          <span className="spacer" />
          {history.length > 0 && <><button className="btn" onClick={exportReport}>Export Report</button><button className="btn destructive" onClick={() => void clear()}>Clear History</button></>}
        </div>
        {history.length === 0 && <div className="col muted" style={{ alignItems: 'center', padding: 40, gap: 8 }}><Icon name="clock.arrow.circlepath" size={32} /><strong style={{ color: 'var(--text)' }}>No history yet</strong>Completed tools will appear here.</div>}
        {history.length > 0 && visible.length === 0 && <div className="col muted" style={{ alignItems: 'center', padding: 40 }}>No results for “{search}”</div>}
        <div className="col" style={{ gap: 10 }}>
          {visible.map((item) => {
            const reopen = item.tool === 'Image Splitter'
            return (
              <Card key={item.id} className="history-row">
                <span style={{ color: item.output === null ? 'var(--secondary)' : 'var(--green)', display: 'grid' }}><Icon name={item.output === null ? 'exclamationmark.circle' : 'checkmark.circle.fill'} size={18} /></span>
                <div className="text">
                  <strong style={{ fontSize: 14 }}>{item.tool}</strong>
                  <span className="caption ellipsis">{basename(item.input)} · {item.result}</span>
                  <span className="caption2 tertiary">{date(item.date)}</span>
                </div>
                {item.output && <button className="btn" disabled={!exists[item.output]} onClick={() => void wiz.shell.show(item.output!)}>Show</button>}
                <button className="btn" disabled={!repeatable.includes(item.tool) || !exists[item.input]} onClick={() => void repeat(item)}>{reopen ? 'Reopen' : 'Repeat'}</button>
                <button className="btn plain icon" onClick={() => void remove(item.id)} data-tip="Remove record" aria-label="Remove record"><Icon name="trash" size={15} /></button>
              </Card>
            )
          })}
        </div>
      </div>
    </div>
  )
}
