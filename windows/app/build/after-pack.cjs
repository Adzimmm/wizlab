// Gives WizLab.exe its icon and version details without Wine (resedit edits the Windows resources directly).
const { readFileSync, writeFileSync } = require('node:fs')
const { join } = require('node:path')

exports.default = async function afterPack(context) {
  if (context.electronPlatformName !== 'win32') return
  const ResEdit = await import('resedit')
  const { version } = context.packager.appInfo
  const exePath = join(context.appOutDir, `${context.packager.appInfo.productFilename}.exe`)
  const exe = ResEdit.NtExecutable.from(readFileSync(exePath), { ignoreCert: true })
  const res = ResEdit.NtExecutableResource.from(exe)
  const icon = ResEdit.Data.IconFile.from(readFileSync(join(__dirname, 'icon.ico')))
  const group = ResEdit.Resource.IconGroupEntry.fromEntries(res.entries)[0]
  ResEdit.Resource.IconGroupEntry.replaceIconsForResource(res.entries, group ? group.id : 1, group ? group.lang : 1033, icon.icons.map((i) => i.data))
  const info = ResEdit.Resource.VersionInfo.fromEntries(res.entries)[0] ?? ResEdit.Resource.VersionInfo.createEmpty()
  const [a, b, c] = version.split('.').map(Number)
  info.setFileVersion(a, b, c, 0, 1033)
  info.setProductVersion(a, b, c, 0, 1033)
  info.setStringValues({ lang: 1033, codepage: 1200 }, {
    ProductName: 'WizLab', FileDescription: 'WizLab', CompanyName: 'Adzim', LegalCopyright: '© 2026 Adzim',
    InternalName: 'WizLab', OriginalFilename: 'WizLab.exe', FileVersion: version, ProductVersion: version
  })
  info.outputToResourceEntries(res.entries)
  res.outputResource(exe)
  writeFileSync(exePath, Buffer.from(exe.generate()))
  console.log(`  • WizLab.exe icon and version ${version} set`)
}
