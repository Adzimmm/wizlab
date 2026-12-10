// Checks the Windows package built on this Mac: architecture, GUI subsystem, icon and version of WizLab.exe,
// the bundled engines, and that the app archive holds every part the Windows build needs (and no Mac-only binaries).
import { readFileSync, existsSync, statSync, readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { createRequire } from 'node:module'

const root = resolve(import.meta.dirname, '..')
const require = createRequire(join(root, 'app/package.json'))
const asar = require('@electron/asar')
const ResEdit = await import(require.resolve('resedit'))
const version = JSON.parse(readFileSync(join(root, 'app/package.json'), 'utf8')).version
const unpacked = join(root, 'dist/win-unpacked')
const results = []
const check = (name, ok, detail = '') => { results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ' — ' + detail : ''}`); console.log(results.at(-1)) }

function pe(file) {
  const b = readFileSync(file)
  const at = b.readUInt32LE(0x3c)
  const machine = b.readUInt16LE(at + 4)
  const subsystem = b.readUInt16LE(at + 24 + 68)
  return { x64: b.toString('ascii', at, at + 4) === 'PE\0\0' && machine === 0x8664, gui: subsystem === 2, console: subsystem === 3 }
}

const exe = join(unpacked, 'WizLab.exe')
const info = pe(exe)
check('WizLab.exe is a 64-bit Windows GUI program', info.x64 && info.gui)
const res = ResEdit.NtExecutableResource.from(ResEdit.NtExecutable.from(readFileSync(exe), { ignoreCert: true }))
const icons = ResEdit.Resource.IconGroupEntry.fromEntries(res.entries)
check('WizLab.exe carries the WizLab icon (7 sizes)', icons.length > 0 && icons[0].icons.length === 7, `${icons[0]?.icons.length ?? 0} sizes`)
const strings = ResEdit.Resource.VersionInfo.fromEntries(res.entries)[0]?.getStringValues({ lang: 1033, codepage: 1200 }) ?? {}
check(`WizLab.exe version details say WizLab ${version}`, strings.ProductName === 'WizLab' && strings.ProductVersion === version, `${strings.ProductName} ${strings.ProductVersion}`)
for (const name of ['ffmpeg.exe', 'ffprobe.exe', 'yt-dlp.exe', 'pdfium.dll', 'wizbridge.dll']) {
  const file = join(unpacked, 'resources/bin', name)
  check(`engine ${name} is bundled for 64-bit Windows`, existsSync(file) && pe(file).x64)
}
const archive = join(unpacked, 'resources/app.asar')
const listed = asar.listPackage(archive, { isPack: false }).map((p) => p.replace(/\\/g, '/'))
for (const needed of ['/out/main/index.js', '/out/preload/index.js', '/out/renderer/index.html', '/out/renderer/pdfjs/wasm', '/resources/icon.png',
  '/node_modules/pdf-lib', '/node_modules/docx', '/node_modules/fflate', '/node_modules/@imagemagick/magick-wasm/dist/x86/magick.wasm']) {
  check(`app contains ${needed}`, listed.some((p) => p === needed || p.startsWith(needed + '/')))
}
const sharpWin = join(unpacked, 'resources/app.asar.unpacked/node_modules/@img/sharp-win32-x64/lib/sharp-win32-x64-0.35.5.node')
check('sharp for Windows x64 is unpacked next to the archive', existsSync(sharpWin) && pe(sharpWin).x64)
const koffiWin = join(unpacked, 'resources/app.asar.unpacked/node_modules/@koromix/koffi-win32-x64/win32_x64/koffi.node')
check('koffi (Edit Text) for Windows x64 is unpacked next to the archive', existsSync(koffiWin) && pe(koffiWin).x64)
check('no Mac-only binaries are shipped', !listed.some((p) => /sharp-(libvips-)?darwin|koffi-darwin|magick-wasm\/dist\/x64/.test(p)) && !existsSync(join(unpacked, 'resources/app.asar.unpacked/node_modules/@img/sharp-darwin-arm64')))
const setup = join(root, 'dist', `WizLab Windows Setup ${version}.exe`)
check('installer was built', existsSync(setup), existsSync(setup) ? `${(statSync(setup).size / 1048576).toFixed(1)} MB` : 'missing')
const size = (dir) => readdirSync(dir, { withFileTypes: true }).reduce((n, e) => n + (e.isDirectory() ? size(join(dir, e.name)) : statSync(join(dir, e.name)).size), 0)
console.log(`installed size about ${(size(unpacked) / 1048576).toFixed(0)} MB`)
console.log(results.every((r) => r.startsWith('PASS')) ? 'ALL PACKAGE CHECKS PASSED' : 'SOME PACKAGE CHECKS FAILED')
process.exit(results.every((r) => r.startsWith('PASS')) ? 0 : 1)
