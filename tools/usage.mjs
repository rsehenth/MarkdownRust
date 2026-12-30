// node usage.mjs <old.exe> <new.exe> [pairs]: what two builds keep after large documents are closed, and the processor
// time they take while nobody touches them. Alternates them, with new profiles, on copies of the invented documents.
// One launch of each is discarded. Prints medians (lowest-highest).
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { drive, sleep } from './launch.mjs'
import { FIXTURES, RESULTS } from './paths.mjs'

const [before, after, pairs = '3'] = process.argv.slice(2)
const IDLE = 6000
const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
const cell = (list) => `${median(list).toFixed(1)} (${Math.min(...list).toFixed(1)}-${Math.max(...list).toFixed(1)})`
let runs = 0
async function measure(exe) {
  const folder = path.join(RESULTS, `usage-${process.pid}`, `${++runs}`)
  const profile = path.join(folder, 'profile')
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'settings.json'), '{"follow_system":false,"language":"en"}')
  const files = ['small.md', 'large.md', 'log-100k.log'].map((name) => {
    fs.copyFileSync(path.join(FIXTURES, name), path.join(folder, name))
    return path.join(folder, name)
  })
  const result = {}
  const memory = async (app) => (await app.ask('mem', 'mem')).processes.reduce((sum, p) => sum + p.privateWorkingSet, 0) / 1048576
  const processor = async (app) => {
    const own = (await app.ask('mem', 'mem')).processes.map((p) => p.pid).join(',')
    const time = () => Number(execFileSync('powershell', ['-NoProfile', '-Command', `(Get-Process -Id ${own} | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum`]).toString().replace(',', '.'))
    const begin = time()
    await sleep(IDLE)
    return time() - begin
  }
  const seen = async (name, app) => {
    await sleep(2500)
    result[name] = await memory(app)
  }
  const { app, state } = await drive(profile, { exe: path.resolve(exe), files, keys: 'wait:open ctrl-shift-tab wait:both ctrl-w wait:one ctrl-w wait:none', steps: {
    open: (_, app) => seen('log', app),
    both: async (_, app) => {
      await seen('both', app)
      result.idle = await processor(app)
    },
    one: (_, app) => seen('one closed', app),
    none: (_, app) => seen('both closed', app),
  } })
  await app.ask('kill', 'killed')
  if (state.tabs.length !== 1) throw new Error(`${state.tabs.length} tabs at the end`)
  return result
}

const samples = { old: [], new: [] }
for (let pair = -1; pair < Number(pairs); pair++) {
  for (const name of pair % 2 ? ['old', 'new'] : ['new', 'old']) {
    const sample = await measure(name === 'old' ? before : after)
    if (pair >= 0) samples[name].push(sample)
  }
}
for (const [name, list] of Object.entries(samples)) {
  const of = (key, unit) => `${key} ${cell(list.map((sample) => sample[key]))} ${unit}`
  console.log(name, of('log', 'MiB'), of('both', 'MiB'), of('one closed', 'MiB'), of('both closed', 'MiB'), of('idle', `ms of ${IDLE}`))
}
