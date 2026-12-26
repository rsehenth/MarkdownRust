// node a11ycost.mjs <file> <pairs>: time per key with and without a screen reader connected.
// Works on a copy. The UI Automation question of the probe is what turns the tree on.
import fs from 'node:fs'
import path from 'node:path'
import { copyInto, launch, sleep } from './launch.mjs'
import { RESULTS, RUST_EXE } from './paths.mjs'

const [file, pairs = '3'] = process.argv.slice(2)
const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
const samples = { off: [], on: [] }
for (let i = 0; i < Number(pairs); i++) {
  for (const mode of i % 2 ? ['on', 'off'] : ['off', 'on']) {
    const folder = path.join(RESULTS, `a11ycost-${process.pid}-${i}-${mode}`)
    const report = path.join(folder, 'report.json')
    const run = launch([RUST_EXE, copyInto(folder, path.resolve(file)), '--drive', report])
    await run.next('visible')
    if (mode === 'on') await run.ask('uia 5', 'uia')
    for (let n = 0; n < 600 && !fs.existsSync(report); n++) await sleep(100)
    const { keys, p95 } = JSON.parse(fs.readFileSync(report, 'utf8'))
    await run.ask('kill', 'killed')
    samples[mode].push({ key: median(keys), p95 })
  }
}
for (const [mode, list] of Object.entries(samples)) {
  console.log(`screen reader ${mode}: key ${list.map((s) => s.key.toFixed(1)).join(' ')} ms, scroll p95 ${list.map((s) => s.p95.toFixed(1)).join(' ')} ms`)
}
