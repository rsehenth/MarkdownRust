// node report.mjs: median (lowest-highest) of every scenario in results/, one line per program.
import fs from 'node:fs'
import path from 'node:path'
import { RESULTS } from './paths.mjs'

const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
const cell = (list, digits = 0) => `${median(list).toFixed(digits)} (${Math.min(...list).toFixed(digits)}-${Math.max(...list).toFixed(digits)})`
const total = (processes) => processes.reduce((sum, p) => sum + (p.privateWorkingSet ?? NaN), 0) / 1048576
for (const file of fs.readdirSync(RESULTS).filter((name) => /-(warm|cold|startup)\.json$/.test(name))) {
  const samples = JSON.parse(fs.readFileSync(path.join(RESULTS, file), 'utf8'))
  for (const app of ['electron', 'rust']) {
    const own = samples.filter((sample) => sample.app === app)
    const row = { file, app, runs: own.length, ready: cell(own.map((s) => s.ready)) }
    if (own[0]?.processes) Object.assign(row, {
      rest: cell(own.map((s) => total(s.processes))),
      after: cell(own.map((s) => total(s.processesAfter))),
      key: cell(own.map((s) => median(s.keys)), 1),
      p95: cell(own.map((s) => s.scroll?.p95 ?? NaN), 1),
      valid: own.every((s) => s.typed && s.untouched)
    })
    console.log(Object.values(row).join(' | '))
  }
}
