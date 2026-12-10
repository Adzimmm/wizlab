// Output naming, as OutputPolicy in AppFeatures.swift: stem + suffix, then _2, _3… unless "replace" is on.
import { promises as fs } from 'node:fs'
import { join } from 'node:path'
import type { OutputPolicy } from '../shared/types'

const forbidden = /[\\/:*?"<>|\u0000-\u001f]/g

export function cleanStem(stem: string): string {
  const cleaned = stem.replace(forbidden, '-').replace(/[. ]+$/, '').trim()
  return cleaned === '' ? 'WizLab' : cleaned
}

export function outputBase(stem: string, suffix: string): string {
  const cleanedSuffix = suffix.replace(forbidden, '-')
  return cleanStem(stem) + (cleanedSuffix === '' ? '_WiseLab' : cleanedSuffix)
}

export async function saveOutput(data: Uint8Array, stem: string, ext: string, policy: OutputPolicy): Promise<string> {
  await fs.mkdir(policy.folder, { recursive: true })
  const base = outputBase(stem, policy.suffix)
  for (let n = 1; n < 100000; n++) {
    const target = join(policy.folder, `${base}${n === 1 ? '' : `_${n}`}.${ext}`)
    if (policy.replace) {
      const temporary = `${target}.${process.pid}.tmp`
      await fs.writeFile(temporary, data)
      await fs.rename(temporary, target)
      return target
    }
    try {
      await fs.writeFile(target, data, { flag: 'wx' })
      return target
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error
    }
  }
  throw new Error('No free file name was found in the output folder.')
}

/** A new folder "name", "name (2)", … inside parent — used by the Image Splitter. */
export async function uniqueFolder(parent: string, name: string): Promise<string> {
  await fs.mkdir(parent, { recursive: true })
  for (let n = 1; n < 10000; n++) {
    const target = join(parent, n === 1 ? name : `${name} (${n})`)
    try {
      await fs.mkdir(target)
      return target
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'EEXIST') throw error
    }
  }
  throw new Error('No free folder name was found.')
}
