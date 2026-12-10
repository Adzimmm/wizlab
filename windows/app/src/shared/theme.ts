// Accent presets and tool icon colours, matching StudioStyle.swift in the Mac app.

export const accentPresets: { name: string; light: string; dark: string }[] = [
  { name: 'Ocean', light: '#0057B8', dark: '#80BEFF' },
  { name: 'Iris', light: '#6A00A8', dark: '#D3A1FF' },
  { name: 'Rose', light: '#B00020', dark: '#FF93AA' },
  { name: 'Mint', light: '#006B3C', dark: '#6FE0B1' },
  { name: 'Amber', light: '#9A4D00', dark: '#FFC477' },
  { name: 'Lagoon', light: '#007C91', dark: '#6DDDEB' }
]

export function accentFor(hex: string, dark: boolean): string {
  const preset = accentPresets.find((p) => p.light === hex) ?? accentPresets[0]
  return dark ? preset.dark : preset.light
}

const palettes: [string, string][] = [
  ['#FF835D', '#D83051'],
  ['#45B8FF', '#215ED7'],
  ['#BA7EFF', '#7439D6'],
  ['#25CBB5', '#007C78'],
  ['#FFBC58', '#C65B06']
]

/** Same colour pick as ColorfulToolIcon: the UTF-8 byte sum of the Mac symbol name. */
export function iconColors(symbol: string): [string, string] {
  if (symbol === 'film.stack') return ['#EE76A5', '#A23FD1']
  let sum = 0
  for (const byte of new TextEncoder().encode(symbol)) sum += byte
  return palettes[sum % palettes.length]
}
