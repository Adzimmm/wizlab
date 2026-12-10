// Image Splitter slice maths, the same as SlicePlan in Splitter.swift.

export interface SlicePlan {
  width: number
  height: number
  count: number
  tile: number
  padding: boolean
  total: number
  offset: number
}

export function slicePlan(width: number, height: number, mode: 'Slides' | 'Width', count: number, pixelWidth: number, padding: boolean): SlicePlan {
  const target = Math.min(width, Math.max(1, Math.round(pixelWidth) || 1))
  const wanted = mode === 'Slides'
    ? Math.max(1, Math.min(100, Math.round(count) || 1))
    : padding ? Math.ceil(width / target) : Math.max(1, Math.floor(width / target))
  const n = Math.max(1, Math.min(wanted, width))
  const tile = mode === 'Width' ? target : padding ? Math.ceil(width / n) : Math.floor(width / n)
  const total = n * tile
  const offset = padding ? 0 : Math.max(0, Math.floor((width - total) / 2))
  return { width, height, count: n, tile, padding, total, offset }
}
