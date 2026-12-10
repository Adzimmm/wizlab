// The Mac app's SF Symbol names mapped to Lucide icons, so screens read the same on Windows.
import {
  ArrowDownToLine, ArrowRight, ArrowUpDown, ArrowUpRight, AudioWaveform, Check, ChevronDown, ChevronLeft, ChevronRight, ChevronUp,
  Circle, CircleAlert, CircleArrowDown, CircleCheck, CircleMinus, CirclePlus, Clipboard, Columns3, Download, Expand, FileArchive,
  FilePlus, FileText, Film, Folder, Globe, Grid3x3, History, House, Image, ImageDown, ImageOff, ImagePlus, Images, Inbox, Info,
  Keyboard, LayoutGrid, Link, Maximize2, Minimize2, Minus, Monitor, Moon, MoveHorizontal, Music, PanelLeft, Pause, Pin, Play, Plus,
  Redo2, RefreshCw, RotateCw, Scissors, Search, Share, ShieldCheck, SlidersHorizontal, Sparkles, SquarePen, SquarePlay, Star, Sun,
  Trash2, Undo2, Users, X, MousePointer2, Highlighter, Underline, Strikethrough, MessageSquareText, Square, PenLine, TextCursorInput, CopyPlus, Type, Signature, IdCard, SquareX, Bold, Italic, type LucideIcon
} from 'lucide-react'

const map: Record<string, LucideIcon> = {
  house: House, 'doc.richtext': FileText, 'photo.stack': Images, 'arrow.down.circle': CircleArrowDown, 'clock.arrow.circlepath': History,
  'slider.horizontal.3': SlidersHorizontal, 'square.grid.3x3': Grid3x3, 'film.stack': Film, 'arrow.triangle.2.circlepath': RefreshCw,
  'photo.badge.arrow.down': ImageDown, sparkles: Sparkles, 'square.and.arrow.down': Download, 'lock.shield': ShieldCheck, folder: Folder,
  magnifyingglass: Search, star: Star, 'star.fill': Star, 'play.rectangle': SquarePlay, 'play.rectangle.fill': SquarePlay, waveform: AudioWaveform,
  link: Link, clipboard: Clipboard, 'doc.badge.plus': FilePlus, 'square.grid.2x2': LayoutGrid, 'arrow.down.right.and.arrow.up.left': Minimize2,
  'arrow.up.left.and.arrow.down.right': Maximize2, 'square.and.pencil': SquarePen, 'rotate.right': RotateCw, trash: Trash2, scissors: Scissors,
  plus: Plus, minus: Minus, xmark: X, 'chevron.left': ChevronLeft, 'chevron.right': ChevronRight, 'chevron.up': ChevronUp, 'chevron.down': ChevronDown,
  checkmark: Check, 'checkmark.circle': CircleCheck, 'checkmark.circle.fill': CircleCheck, 'exclamationmark.circle': CircleAlert, 'info.circle': Info,
  'sun.max': Sun, moon: Moon, desktopcomputer: Monitor, 'doc.zipper': FileArchive, 'photo.badge.plus': ImagePlus, 'arrow.uturn.backward': Undo2,
  'arrow.uturn.forward': Redo2, 'doc.text': FileText, photo: Image, film: Film, 'arrow.up.right': ArrowUpRight, 'play.fill': Play, 'pause.fill': Pause,
  'sidebar.left': PanelLeft, 'arrow.right': ArrowRight, 'arrow.down.to.line': ArrowDownToLine, 'square.and.arrow.up': Share, 'doc.viewfinder': Expand,
  'arrow.left.and.right': MoveHorizontal, 'minus.circle': CircleMinus, 'plus.circle': CirclePlus, globe: Globe, 'doc.plaintext': FileText,
  'tray.full': Inbox, 'rectangle.split.3x1': Columns3, 'music.note': Music, 'person.2.fill': Users, 'pin.fill': Pin, 'arrow.up.arrow.down': ArrowUpDown,
  'photo.badge.exclamationmark': ImageOff, circle: Circle, keyboard: Keyboard, cursorarrow: MousePointer2, highlighter: Highlighter,
  underline: Underline, strikethrough: Strikethrough, 'text.bubble': MessageSquareText, rectangle: Square, 'pencil.tip': PenLine,
  'character.cursor.ibeam': TextCursorInput, 'plus.rectangle.on.rectangle': CopyPlus, textformat: Type, signature: Signature, 'person.text.rectangle': IdCard,
  'rectangle.inset.filled': SquareX, bold: Bold, italic: Italic
}

export function Icon({ name, size = 16, className, strokeWidth }: { name: string; size?: number; className?: string; strokeWidth?: number }) {
  const Component = map[name] ?? Circle
  const filled = name.endsWith('.fill') && (name.startsWith('star') || name.startsWith('circle'))
  return <Component size={size} className={className} strokeWidth={strokeWidth ?? 1.8} fill={filled ? 'currentColor' : 'none'} aria-hidden="true" />
}
