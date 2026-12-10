// Image Tools: the shared image selection and the five image tools (ToolHubView for images).
import { addImagesToInbox, app, navigate, useStore } from '../store'
import { basename, kindOf, wiz } from '../api'
import { Card, DropArea, Heading, ToolIcon, WorkflowSteps, useImagePreview, useFileDrop } from '../ui'
import { Icon } from '../icons'
import { splitterLoad } from './Splitter'
import { gifLoad } from './VideoGif'
import { converterAdd } from './Converter'
import { compressorAdd } from './Compressor'

export const imageTools = [
  { id: 'splitter', title: 'Image Splitter', detail: 'Split a wide image into slides or equal-width slices.', icon: 'square.grid.3x3' },
  { id: 'gif', title: 'Video to GIF', detail: 'Trim a video into a looping GIF. Preview before saving.', icon: 'film.stack' },
  { id: 'raw', title: 'Image Converter', detail: 'Convert SVG, RAW and photos to popular formats.', icon: 'arrow.triangle.2.circlepath' },
  { id: 'image-compressor', title: 'Compress Images', detail: 'Reduce image size in batches with a preview.', icon: 'photo.badge.arrow.down' },
  { id: 'enhance', title: 'Image Enhancer', detail: 'AI upscale 2× or 4× with a before / after preview.', icon: 'sparkles' }
]

/** Images join the selection; a video opens Video to GIF. */
export function addImagesOrVideo(paths: string[]): void {
  const video = paths.find((p) => kindOf(p) === 'video')
  if (video) { void gifLoad(video); navigate('gif') }
  const images = paths.filter((p) => kindOf(p) === 'image')
  if (images.length) addImagesToInbox(images)
}

function InboxPreview() {
  const { imageInbox, selectedImage } = useStore(app)
  const selected = selectedImage && imageInbox.includes(selectedImage) ? selectedImage : imageInbox[0]
  const { url, failed } = useImagePreview(selected, 1400)
  const { props } = useFileDrop(addImagesOrVideo)
  const choose = async () => { const paths = await wiz.dialog.open('any', true); if (paths.length) addImagesOrVideo(paths) }
  const remove = () => {
    const inbox = imageInbox.filter((p) => p !== selected)
    app.set({ imageInbox: inbox, selectedImage: inbox[0] ?? null })
  }
  return (
    <Card className="pad-sm col" {...props}>
      <div className="row">
        <strong className="ellipsis" style={{ fontSize: 13 }}>{basename(selected)}</strong>
        <span className="caption">{imageInbox.length} image{imageInbox.length === 1 ? '' : 's'}</span>
        <span className="spacer" />
        <button className="btn plain icon" onClick={choose} data-tip="Add images or choose a video" aria-label="Add images"><Icon name="plus" /></button>
        <button className="btn plain icon" onClick={remove} data-tip="Remove this image from the workspace" aria-label="Remove image"><Icon name="xmark" /></button>
      </div>
      <div className="inbox-preview">
        {url ? <img src={url} alt={`Preview of ${basename(selected)}`} /> : failed ? <span className="caption row"><Icon name="photo.badge.exclamationmark" />Preview unavailable — choose a tool to continue</span> : <span className="caption">Loading preview…</span>}
      </div>
      {imageInbox.length > 1 && (
        <div className="chips">
          {imageInbox.map((p) => <button key={p} className={`chip${p === selected ? ' on' : ''}`} onClick={() => app.set({ selectedImage: p })} data-tip={basename(p)}>{basename(p)}</button>)}
        </div>
      )}
    </Card>
  )
}

export function ImageHub() {
  const { imageInbox, selectedImage } = useStore(app)
  const choose = async () => { const paths = await wiz.dialog.open('any', true); if (paths.length) addImagesOrVideo(paths) }
  const open = (id: string) => {
    if (id === 'enhance') return
    if (imageInbox.length) {
      const first = selectedImage && imageInbox.includes(selectedImage) ? selectedImage : imageInbox[0]
      if (id === 'splitter') void splitterLoad(first)
      if (id === 'raw') converterAdd(imageInbox, true)
      if (id === 'image-compressor') compressorAdd('Image', imageInbox, true)
    }
    if (id === 'image-compressor') { app.set({ compressorCategory: 'Image' }); navigate('compressor') }
    else navigate(id)
  }
  return (
    <div className="scroll">
      <div className="page" style={{ maxWidth: 1180, padding: 30 }}>
        <Heading title="Image Tools" subtitle="Convert, compress, enhance — or turn your favourite moment into a GIF." icon="photo.stack" />
        <WorkflowSteps current={imageInbox.length ? 1 : 0} />
        {imageInbox.length ? <InboxPreview /> : (
          <DropArea title="Drop images or a video here" detail="Images for your tools · A video opens Video to GIF" symbol="photo.badge.plus" onChoose={choose} onAdd={addImagesOrVideo} />
        )}
        <div className="row">
          <span className="section-title">Choose your next step</span>
          <span className="spacer" />
          <span className="caption">{imageTools.length} tools</span>
        </div>
        <div className="tool-grid">
          {imageTools.map((tool) => (
            <button key={tool.id} className="card tool-card hover-lift" disabled={tool.id === 'enhance'} onClick={() => open(tool.id)}
              data-tip={tool.id === 'enhance' ? 'Image Enhancer · Coming Soon' : tool.detail}>
              <ToolIcon symbol={tool.icon} />
              {tool.title}
              {tool.id === 'enhance' && <small>Coming Soon</small>}
            </button>
          ))}
        </div>
        <p className="lock-note"><Icon name="lock.shield" size={13} />Image, PDF and GIF processing stays on your PC.</p>
      </div>
    </div>
  )
}
