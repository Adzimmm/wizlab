// State shared by the Insert tab and the page overlay.
import { createStore } from '../../store'
import { defaultStamp, defaultTextStyle, type ICStamp, type TextStyle } from './insertEngine'

export interface InsertState {
  tab: 'annotate' | 'insert' | 'editText'
  line: { page: number; picked: import('../../api').PickedLine; x: number; y: number; w: number; h: number; scale: number } | null
  lineText: string
  lineStyle: import('./editText').LineStyle
  style: TextStyle
  editing: { page: number; x: number; y: number; pdfX: number; pdfY: number } | null
  image: { data: Uint8Array; kind: 'jpg' | 'png'; width: number; height: number; name: string } | null
  stamp: ICStamp
  stampAll: boolean
  redactions: { page: number; quads: number[] }[]
}

export const insertState = createStore<InsertState>({
  tab: 'annotate', line: null, lineText: '', lineStyle: { family: 'Original', size: 12, color: [0, 0, 0], bold: false, italic: false, underline: false, strike: false }, style: defaultTextStyle, editing: null, image: null, stamp: defaultStamp, stampAll: true, redactions: []
})
