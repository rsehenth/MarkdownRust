// node versus.mjs <old.exe> <new.exe> [pairs]: two builds of this program, alternating, on copies of the invented
// documents of the audit and with new profiles. One launch of each is discarded. Prints medians (lowest-highest).
import fs from 'node:fs'
import path from 'node:path'
import { launch, sleep } from './launch.mjs'
import { FIXTURES, RESULTS } from './paths.mjs'

const [before, after, pairs = '3'] = process.argv.slice(2)
const folder = path.join(RESULTS, `versus-${process.pid}`)
const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
const cell = (list, digits = 0) => `${median(list).toFixed(digits)} (${Math.min(...list).toFixed(digits)}-${Math.max(...list).toFixed(digits)})`
const read = async (file) => {
  for (let i = 0; i < 12000 && !fs.existsSync(file); i++) await sleep(5)
  return JSON.parse(fs.readFileSync(file, 'utf8'))
}
let runs = 0
async function measure(exe, scenario) {
  const own = path.join(folder, `${++runs}`)
  fs.mkdirSync(own, { recursive: true })
  const copy = path.join(own, scenario)
  fs.copyFileSync(path.join(FIXTURES, scenario), copy)
  const profile = path.join(own, 'profile')
  fs.mkdirSync(profile, { recursive: true })
  if (scenario.endsWith('.log')) {
    fs.writeFileSync(path.join(profile, 'settings.json'), '{"auto_log_analysis":false}')
  }
  const program = launch([path.resolve(exe), copy, '--profile', profile, '--drive', path.join(own, 'report.json'), ...(scenario.endsWith('.log') ? ['--source'] : [])])
  const { at } = await program.next('spawn')
  const ready = (await read(path.join(own, 'report.ready'))) - at
  const memory = async () => (await program.ask('mem', 'mem')).processes.reduce((sum, p) => sum + p.privateWorkingSet, 0) / 1048576
  await sleep(2500)
  const rest = await memory()
  const report = await read(path.join(own, 'report.json'))
  if (report.error || !report.typed) throw new Error(`${scenario}: ${report.error ?? 'not typed'}`)
  const used = await memory()
  await program.ask('kill', 'killed')
  return { ready, rest, used, key: median(report.keys), p95: report.p95 }
}

for (const scenario of ['empty.md', 'small.md', 'large.md', 'log-10k.log', 'log-100k.log']) {
  const samples = { old: [], new: [] }
  for (let pair = -1; pair < Number(pairs); pair++) {
    for (const name of pair % 2 ? ['old', 'new'] : ['new', 'old']) {
      const sample = await measure(name === 'old' ? before : after, scenario)
      if (pair >= 0) samples[name].push(sample)
    }
  }
  for (const [name, list] of Object.entries(samples)) {
    const of = (key, digits) => `${key} ${cell(list.map((s) => s[key]), digits)}`
    console.log(scenario, name, of('ready'), of('rest', 1), of('used', 1), of('key', 1), of('p95', 1))
  }
}
