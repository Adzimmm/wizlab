// Builds build/icon.ico (16–256 px, PNG entries) from resources/icon.png.
const { readFileSync, writeFileSync } = require('node:fs')
const { join } = require('node:path')
const sharp = require('sharp')

;(async () => {
  const source = readFileSync(join(__dirname, '../resources/icon.png'))
  const sizes = [16, 24, 32, 48, 64, 128, 256]
  const images = await Promise.all(sizes.map((s) => sharp(source).resize(s, s, { kernel: 'lanczos3' }).png().toBuffer()))
  const header = Buffer.alloc(6 + 16 * sizes.length)
  header.writeUInt16LE(0, 0); header.writeUInt16LE(1, 2); header.writeUInt16LE(sizes.length, 4)
  let offset = header.length
  sizes.forEach((s, i) => {
    const e = 6 + i * 16
    header.writeUInt8(s === 256 ? 0 : s, e); header.writeUInt8(s === 256 ? 0 : s, e + 1)
    header.writeUInt8(0, e + 2); header.writeUInt8(0, e + 3); header.writeUInt16LE(1, e + 4); header.writeUInt16LE(32, e + 6)
    header.writeUInt32LE(images[i].length, e + 8); header.writeUInt32LE(offset, e + 12)
    offset += images[i].length
  })
  writeFileSync(join(__dirname, 'icon.ico'), Buffer.concat([header, ...images]))
  console.log('icon.ico', sizes.join(' '))
})()
