import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { copyFile, mkdir, readdir, writeFile } from 'node:fs/promises'
import { join } from 'node:path'

const extensions = { nsis: '.exe', dmg: '.dmg', deb: '.deb', appimage: '.AppImage' }
const output = 'artifacts'
await mkdir(output)
const checksums = []
for (const format of process.argv[2].split(',')) {
  const dir = join('src-tauri/target/release/bundle', format)
  const files = (await readdir(dir)).filter(file => file.endsWith(extensions[format]))
  if (files.length !== 1) throw new Error(`Expected one ${format} installer in ${dir}, got ${files.length}`)
  const [file] = files
  const target = join(output, file)
  await copyFile(join(dir, file), target)
  const hash = createHash('sha256')
  for await (const chunk of createReadStream(target)) hash.update(chunk)
  checksums.push(`${hash.digest('hex')}  ${file}`)
}
await writeFile(join(output, 'SHA256SUMS'), checksums.join('\n') + '\n')
