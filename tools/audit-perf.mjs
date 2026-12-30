// node tools/audit-perf.mjs <published.exe> <candidate.exe> [pairs]
// Coarse log action timings and targeted memory cases on the private desktop.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { drive, sleep } from './launch.mjs'
import { FIXTURES, RESULTS } from './paths.mjs'

const [before, after, count = '3'] = process.argv.slice(2)
const pairs = Number(count)
assert.ok(before && after && Number.isInteger(pairs) && pairs > 0)
const folder = path.join(RESULTS, `audit-perf-${process.pid}`)
const copy = (dir, name) => {
  const target = path.join(dir, name)
  fs.copyFileSync(path.join(FIXTURES, name), target)
  return target
}
const memory = async (app) => (await app.ask('mem', 'mem')).processes
  .reduce((total, proc) => total + proc.privateWorkingSet, 0) / 1048576
const base = { follow_system: false, dark: false, language: 'en' }

async function measure(name, exe, dir) {
  const profile = path.join(dir, 'profile')
  fs.mkdirSync(profile, { recursive: true })
  const run = async (options, finish) => {
    const { app, state } = await drive(profile, { exe: path.resolve(exe), ...options })
    try {
      return await finish(app, state)
    } finally {
      await app.ask('kill', 'killed')
    }
  }
  if (name === 'single-line') {
    const file = path.join(dir, 'single.log')
    const row = '{"level":"info","id":12345,"text":"some words here"},'
    fs.writeFileSync(file, '{"items":[' + row.repeat(60_000) + '0]}\n')
    fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify(base))
    return run({ files: [file] }, async (app, state) => {
      assert.equal(state.log, 1)
      return { working_set_MiB: await memory(app) }
    })
  }
  if (name === 'folder-search') {
    const logs = path.join(dir, 'logs')
    fs.mkdirSync(logs)
    copy(logs, 'log-100k.log')
    fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify(base))
    fs.writeFileSync(path.join(profile, 'session.json'), JSON.stringify({
      open: [], active: 0, folders: [logs], unfolded: [],
    }))
    let initial, peak
    return run({
      keys: 'ctrl-shift-f wait:before type:e wait:after',
      steps: {
        async before(_, app) {
          initial = await memory(app)
          peak = initial
        },
        async after(_, app) {
          for (let i = 0; i < 20; i++) {
            peak = Math.max(peak, await memory(app))
            await sleep(50)
          }
        },
      },
    }, async (app, state) => {
      assert.ok(state.found.length > 0, 'the folder search should return matches')
      return { before_MiB: initial, sampled_peak_MiB: peak, final_MiB: await memory(app) }
    })
  }
  const file = copy(dir, name)
  const rows = name === 'log-10k.log' ? 10_000 : 100_000
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({
    ...base, auto_log_analysis: false,
  }))
  let begin, analyzeMs, filterMs
  return run({
    files: [file],
    keys: 'wait:before ctrl-shift-l wait:analyzed ctrl-f wait:filter type:service-1 wait:filtered',
    steps: {
      before(state) {
        assert.equal(state.log, null)
        begin = performance.now()
      },
      analyzed(state) {
        analyzeMs = performance.now() - begin
        assert.equal(state.log, rows)
      },
      filter() {
        begin = performance.now()
      },
      filtered(state) {
        filterMs = performance.now() - begin
        assert.ok(state.log > 0 && state.log < rows, `unexpected filtered count ${state.log}`)
      },
    },
  }, async (_, state) => ({ analyze_step_ms: analyzeMs, filter_step_ms: filterMs, filtered_rows: state.log }))
}

for (const name of ['log-10k.log', 'log-100k.log', 'single-line', 'folder-search']) {
  const samples = { old: [], new: [] }
  for (let pair = -1; pair < pairs; pair++) {
    for (const side of pair % 2 ? ['old', 'new'] : ['new', 'old']) {
      const result = await measure(name, side === 'old' ? before : after, path.join(folder, name, `${pair}-${side}`))
      if (pair >= 0) samples[side].push(result)
    }
  }
  fs.writeFileSync(path.join(folder, `${name}.json`), JSON.stringify(samples, null, 2))
  for (const [side, list] of Object.entries(samples)) {
    const summary = Object.keys(list[0]).map((key) => {
      const values = list.map((sample) => sample[key]).sort((a, b) => a - b)
      const middle = (values[Math.floor((pairs - 1) / 2)] + values[Math.floor(pairs / 2)]) / 2
      return `${key} ${middle.toFixed(1)} (${values[0].toFixed(1)}–${values.at(-1).toFixed(1)})`
    })
    console.log(name, side, summary.join(' | '))
  }
}
