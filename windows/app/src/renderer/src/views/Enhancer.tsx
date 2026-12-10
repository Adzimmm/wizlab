// Image Enhancer stays "Coming Soon", exactly as in the Mac app.
import { Icon } from '../icons'

export function Enhancer() {
  return (
    <div className="scroll" style={{ display: 'grid', placeItems: 'center' }}>
      <div className="col" style={{ alignItems: 'center', gap: 10 }}>
        <Icon name="sparkles" size={40} className="tertiary" strokeWidth={1.3} />
        <strong style={{ fontSize: 17 }}>Image Enhancer</strong>
        <span className="muted">Coming Soon</span>
      </div>
    </div>
  )
}
