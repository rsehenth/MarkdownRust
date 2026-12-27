// Collect the license and notice files shipped at the root of each Windows crate.
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from './paths.mjs'

const destination = path.resolve(process.argv[2])
const cache = path.join(ROOT, '.tools/cargo-home/registry/src')
const registries = fs.readdirSync(cache).map((name) => path.join(cache, name))
const licenseFile = /^(licen[cs]e|copying|copyright|notice|unlicense|ofl)(?:$|[._-])/i
const index = ['License files from the Windows x64 dependency build.', 'See THIRD_PARTY_CRATES.txt for the full SPDX inventory.', '']

function collect(src, name, files) {
  const folder = path.join(destination, name)
  fs.mkdirSync(folder, { recursive: true })
  for (const file of files) fs.copyFileSync(path.join(src, file), path.join(folder, file))
}

for (const line of fs.readFileSync(path.join(ROOT, 'THIRD_PARTY_CRATES.txt'), 'utf8').trim().split('\n')) {
  const [pkg, spdx] = line.split('\t')
  const match = /^(\S+) v(\S+)(?: \((vendor\/[^)]+)\))?$/.exec(pkg)
  if (!match) throw new Error(`Unexpected crate inventory entry: ${pkg}`)
  const [, name, version, vendored] = match
  const label = `${name}-${version}`
  const source = vendored ? path.join(ROOT, vendored) :
    registries.map((dir) => path.join(dir, label)).find((dir) => fs.existsSync(dir))
  if (!source) throw new Error(`Dependency is missing from the local Cargo cache: ${label}`)
  const files = fs.readdirSync(source, { withFileTypes: true })
    .filter((entry) => entry.isFile() && licenseFile.test(entry.name)).map((entry) => entry.name)
  const upstream = vendored ?? `https://crates.io/crates/${name}/${version}`
  index.push(`${label} | ${spdx} | ${upstream} | ${files.join(', ') || 'See upstream package'}`)
  if (files.length) collect(source, label, files)
}

collect(path.join(ROOT, 'assets/fonts'), 'fonts', ['DejaVuSansMono_LICENSE', 'open-sans-LICENSE.txt'])
fs.writeFileSync(path.join(destination, 'INDEX.txt'), index.join('\n') + '\n')
console.log(`${index.length - 3} crates indexed, ${index.filter((line) => line.endsWith('See upstream package')).length} refer to their upstream packages for license text.`)
