// node licenses.mjs [--write]: licenses of the crates compiled into the Windows x64 executable.
// --write refreshes THIRD_PARTY_CRATES.txt. Fails on a license outside the accepted list.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from './paths.mjs'

const ACCEPTED = /^(MIT(-0)?|Apache-2\.0( WITH LLVM-exception)?|BSD-[123]-Clause|0BSD|ISC|Zlib|Unlicense|CC0-1\.0|BSL-1\.0|Unicode-3\.0|MPL-2\.0|CDLA-Permissive-2\.0|OFL-1\.1|Ubuntu-font-1\.0|bzip2-1\.0\.6|NCSA|WTFPL)$/
const tree = execFileSync('sh', ['cargo.sh', 'tree', '--locked', '--target', 'x86_64-pc-windows-msvc', '--edges', 'normal', '--prefix', 'none', '--format', '{p}\t{l}\t{r}'], { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 26 })
const rows = [...new Set(tree.split('\n').map((line) => line.replace(/ \(\*\)$/, '').replace(/ \(proc-macro\)/, '').replace(/ \([A-Z]:[^)]*[\\/](vendor)[\\/]([\w-]+)\)/, ' ($1/$2)')).filter(Boolean))]
  .filter((line) => !line.startsWith('markdown-rust ')).sort()
const counts = {}
const refused = []
for (const row of rows) {
  const [name, license = ''] = row.split('\t')
  counts[license] = (counts[license] ?? 0) + 1
  const accepted = license.replace(/[()]/g, '').split(/ OR |\//).some((choice) => choice.split(' AND ').every((part) => ACCEPTED.test(part.trim())))
  if (!accepted) refused.push(`${name}: ${license || 'no license field'}`)
}
console.log(rows.length, 'crates', JSON.stringify(Object.entries(counts).sort((a, b) => b[1] - a[1]), null, 0))
console.log('MPL-2.0 only:', rows.filter((row) => row.split('\t')[1] === 'MPL-2.0').map((row) => row.split('\t')[0]).join(', ') || 'none')
if (process.argv.includes('--write')) fs.writeFileSync(path.join(ROOT, 'THIRD_PARTY_CRATES.txt'), rows.join('\n') + '\n')
if (refused.length) { console.error('Refused:\n' + refused.join('\n')); process.exitCode = 1 }
