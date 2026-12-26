// node mutants.mjs: plants one wrong line per copy and asks which recording notices it.
// "generated" is what Rust Anything records on its own; "inputs" adds our fictitious log lines.
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

const crate = 'unit/rust/facade-rs'
const source = fs.readFileSync(`${crate}/src/log_analysis.rs`, 'utf8')
const mutants = {
  'byte offsets': ['text.encode_utf16().count()', 'text.len()'],
  'Rust white space': [/c == '\\u\{feff\}' \|\| \(c\.is_whitespace\(\) && c != '\\u\{85\}'\)/, 'c.is_whitespace()'],
  'lowercase word accepted': ["&& !rest.starts_with(':')", '&& false'],
  'zero count ignored': ['&& !is_zero_count(rest)', ''],
  'one more pipe field': ['if time.is_some() { 4 }', 'if time.is_some() { 5 }'],
  'blank line joins record': ['(timestamped && blanks.is_empty())', 'timestamped'],
  'first duplicate key wins': ['Some(field) => field.1 = value,', 'Some(_) => {}']
}
const ra = (...args) => spawnSync('sh', ['ra.sh', ...args], { encoding: 'utf8' })
const wanted = Object.entries(mutants)[Number(process.argv[2])]
const [name, [from, to]] = wanted
const flat = (text) => text.replace(/\s+/g, ' ')
const mutated = source.replace(from, () => to)
if (mutated === source) throw new Error(`not found: ${name} ${flat(String(from))}`)
const copy = path.join('mutants', `m${process.argv[2]}`)
fs.cpSync('unit', copy, { recursive: true, filter: (from) => !/[\\/]target$|inputs/.test(from) })
fs.writeFileSync(`${copy}/rust/facade-rs/src/log_analysis.rs`, mutated)
const target = path.join(copy, 'rust/facade-rs')
const row = [name]
const built = ra('build', target)
if (built.status) throw new Error(built.stdout + built.stderr)
for (const extra of [[], ['--inputs', 'inputs.jsonl']]) {
  ra('record', target, ...extra)
  const result = ra('diff', target)
  row.push((result.stdout + result.stderr).match(/\d+\/\d+ cases match/)?.[0] ?? 'no result')
}
console.log(row.join(' | '))
