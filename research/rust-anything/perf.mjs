// node perf.mjs <file> <rounds>: original and port on a whole log, alternating, median (lowest-highest) in ms.
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import { analyzeLog, filterLog } from './unit/logAnalysis.ts'
const port = createRequire(import.meta.url)('./unit/rust/facade-rs/index.cjs')
const [file, rounds] = [process.argv[2], Number(process.argv[3])]
const text = fs.readFileSync(file, 'utf8')
const times = {}
const time = async (name, run) => { const begin = performance.now(); const result = await run(); (times[name] ??= []).push(performance.now() - begin); return result }
let counts, visible
for (let i = -2; i < rounds; i++) {
  if (i === 0) for (const name in times) delete times[name]
  const log = await time('original, as the app runs it (slices of 5000)', () => analyzeLog(text))
  await time('original, without yielding', () => analyzeLog(text, { slice: Infinity }))
  visible = (await time('original, filter', () => filterLog(log, new Set([3]), 'request'))).visible.length
  const ported = await time('port called from Node', () => port.analyze(text))
  counts = [String(log.counts), String(ported.counts)]
  const [analyzed, filtered, seen, ...rest] = spawnSync('perf/target/release/perf.exe', [file, '1'], { encoding: 'utf8' }).stdout.trim().split(' ')
  ;(times['Rust alone, new process each time'] ??= []).push(Number(analyzed))
  ;(times['Rust alone, filter'] ??= []).push(Number(filtered))
  if (counts[0] !== counts[1] || rest.join('').replace(/[[\]]/g, '') !== counts[0] || Number(seen) !== visible) throw new Error('results differ')
}
for (const [name, list] of Object.entries(times)) {
  list.sort((a, b) => a - b)
  console.log(`${name}: ${list[list.length >> 1].toFixed(1)} (${list[0].toFixed(1)}-${list.at(-1).toFixed(1)})`)
}
console.log('same counts and visible lines:', counts[0], visible)
