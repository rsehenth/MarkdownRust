// Collect the license and notice files of each Windows crate, with those of the code and fonts it embeds.
// licenses/ has the texts that a crate does not ship; SOURCES.txt says which crate and version each one is for.
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from './paths.mjs'

const destination = path.resolve(process.argv[2])
const cache = path.join(ROOT, '.tools/cargo-home/registry/src')
const registries = fs.readdirSync(cache).map((name) => path.join(cache, name))
const licenseFile = /(?:^|[_-])(licen[cs]e|copying|copyright|notices?|unlicense|ofl|authors)(?:$|[._-])/i
const notShipped = /(^|\/)(tests?|benches|examples|scripts|[^/]+-tests)\/|\.(rs|toml)$/
const upstreamTexts = new Map(fs.readFileSync(path.join(ROOT, 'licenses/SOURCES.txt'), 'utf8').trim().split('\n')
  .map((line) => line.trim().split('\t')).map(([crate, folder, url]) => [crate, { folder, url }]))
const index = ['License files from the Windows x64 dependency build.', 'See THIRD_PARTY_CRATES.txt for the full SPDX inventory.', '']

function collect(src, name, files) {
  const folder = path.join(destination, name)
  for (const file of files) {
    fs.mkdirSync(path.dirname(path.join(folder, file)), { recursive: true })
    fs.copyFileSync(path.join(src, file), path.join(folder, file))
  }
}

const licensesIn = (folder) => fs.readdirSync(folder, { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile())
  .map((entry) => path.relative(folder, path.join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
  .filter((file) => !notShipped.test(file) && (licenseFile.test(path.basename(file)) || file.startsWith('.licenses/')))
  .sort()

for (const line of fs.readFileSync(path.join(ROOT, 'THIRD_PARTY_CRATES.txt'), 'utf8').trim().split('\n')) {
  const [pkg, spdx] = line.split('\t')
  const match = /^(\S+) v(\S+)(?: \((vendor\/[^)]+)\))?$/.exec(pkg)
  if (!match) throw new Error(`Unexpected crate inventory entry: ${pkg}`)
  const [, name, version, vendored] = match
  const label = `${name}-${version}`
  const source = vendored ? path.join(ROOT, vendored) :
    registries.map((dir) => path.join(dir, label)).find((dir) => fs.existsSync(dir))
  if (!source) throw new Error(`Dependency is missing from the local Cargo cache: ${label}`)
  const files = licensesIn(source)
  collect(source, label, files)
  const text = upstreamTexts.get(label)
  if (text) {
    const folder = path.join(ROOT, 'licenses', text.folder)
    const texts = fs.readdirSync(folder)
    collect(folder, label, texts)
    files.push(...texts)
  }
  // AUTHORS alone is not a license.
  if (!files.some((file) => !/authors/i.test(file))) throw new Error(`No license text for ${label}: add it to licenses/`)
  index.push(`${label} | ${spdx} | ${vendored ?? text?.url ?? `https://crates.io/crates/${name}/${version}`} | ${files.join(', ')}`)
}

collect(path.join(ROOT, 'assets/fonts'), 'fonts', ['DejaVuSansMono_LICENSE', 'open-sans-LICENSE.txt'])
fs.writeFileSync(path.join(destination, 'INDEX.txt'), index.join('\n') + '\n')
console.log(`${index.length - 3} crates indexed, each with a license text.`)
