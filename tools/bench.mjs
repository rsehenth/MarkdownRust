// node bench.mjs <scenario> <pairs> [warm|cold|startup]   (startup: warm, timing only)
// Alternates the published Electron 1.3.0 and the Rust proof, flipping the order at every pair.
// One launch of each is discarded first. Raw samples are appended to results/<scenario>-<mode>.json.
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { ELECTRON_EXE, FIXTURES, PROBE, PROFILES, RESULTS, RUST_EXE } from './paths.mjs'
import { connect, sleep } from './cdp.mjs'

const [scenario, pairs = '6', mode = 'warm'] = process.argv.slice(2)
const file = path.join(FIXTURES, scenario)
const trace = (...args) => process.env.TRACE && console.log(Math.round(performance.now()), ...args)
const digest = () => createHash('sha256').update(fs.readFileSync(file)).digest('hex')
const original = digest()

async function start(app, profile, port) {
  const args = app === 'electron'
    ? [ELECTRON_EXE, `--remote-debugging-port=${port}`, '--disable-features=CalculateNativeWinOcclusion', '--user-data-dir', profile, file]
    : [RUST_EXE, file, '--drive', path.join(profile, 'report.json')]
  const child = spawn(PROBE, args, { stdio: ['pipe', 'pipe', 'inherit'] })
  const events = new Map()
  const waiting = new Map()
  createInterface({ input: child.stdout }).on('line', (line) => {
    if (!line.startsWith('{"event"')) return
    const event = JSON.parse(line)
    if (waiting.has(event.event)) { waiting.get(event.event)(event); waiting.delete(event.event) }
    else events.set(event.event, event)
  })
  child.stdout.on('data', (data) => trace(app, String(data).trim().slice(0, 90)))
  const next = (name) => new Promise((resolve, reject) => {
    if (events.has(name)) { resolve(events.get(name)); events.delete(name); return }
    waiting.set(name, resolve)
    child.once('exit', () => reject(new Error(`${app} ended before "${name}"`)))
  })
  const ended = new Promise((resolve) => child.once('close', resolve))
  return { next, ended, command: (text) => child.stdin.write(`${text}\n`) }
}

// A profile that was used once, with the welcome guide dismissed and no document to restore.
async function template(app) {
  const profile = path.join(PROFILES, `template-${app}`)
  fs.rmSync(profile, { recursive: true, force: true })
  fs.mkdirSync(profile, { recursive: true })
  if (app === 'electron') fs.writeFileSync(path.join(profile, 'welcome-state.json'), '{"version":"1.3.0"}')
  if (mode !== 'cold') {
    const run = await start(app, profile, 9500)
    await run.next('visible')
    await sleep(4000)
    run.command('close')
    await run.ended
    for (const name of ['state', 'poc-state.json', 'recently-used-documents.json', 'report.ready', 'report.json']) fs.rmSync(path.join(profile, name), { recursive: true, force: true })
  }
  return profile
}

const LINE = scenario.endsWith('.md') ? '.mu-container p, .mu-container h1' : '.CodeMirror-line'
const READY = `new Promise((resolve) => {
  const check = () => {
    const line = document.querySelector(${JSON.stringify(LINE)})
    if (line && line.getBoundingClientRect().height > 0) requestAnimationFrame(() => setTimeout(() => resolve(Date.now())))
    else requestAnimationFrame(check)
  }
  check()
})`
const KEYS = `(() => {
  window.__keys = []
  addEventListener('keydown', (event) => {
    const begin = event.timeStamp
    requestAnimationFrame(() => { const { port1, port2 } = new MessageChannel(); port1.onmessage = () => window.__keys.push(performance.now() - begin); port2.postMessage(0) })
  }, true)
  const line = [...document.querySelectorAll(${JSON.stringify(LINE)})].find((e) => { const r = e.getBoundingClientRect(); return r.top > 160 && r.bottom < 650 && r.height > 0 }) ?? document.querySelector(${JSON.stringify(LINE)})
  const box = line.getBoundingClientRect()
  return [box.left + 30, box.top + Math.min(box.height / 2, 14)]
})()`
const SCROLL = `(async () => {
  let node = document.querySelector(${JSON.stringify(LINE)})
  while (node && !(node.scrollHeight > node.clientHeight + 50 && /auto|scroll/.test(getComputedStyle(node).overflowY))) node = node.parentElement
  if (!node) return null
  const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
  node.scrollTop = 0
  await frame(); await frame()
  const times = []
  let last = await frame()
  const end = last + 2500
  while (last < end) { node.scrollTop += 300; const now = await frame(); times.push(now - last); last = now }
  times.sort((a, b) => a - b)
  const begin = performance.now()
  node.scrollTop = node.scrollHeight
  await frame(); await frame()
  return { p50: times[times.length >> 1], p95: times[Math.floor(times.length * 0.95)], frames: times.length, jumpToEnd: performance.now() - begin }
})()`

let launches = 0
async function measure(app, source) {
  // Helpers can hold cache files briefly after the tree ends, so a profile is never reused.
  const profile = path.join(PROFILES, `run-${app}-${process.pid}-${launches}`)
  fs.cpSync(source, profile, { recursive: true })
  const port = 9501 + launches++
  const run = await start(app, profile, port)
  const { at } = await run.next('spawn')
  const visible = run.next('visible')
  if (app === 'rust') {
    const read = async (name) => {
      const report = path.join(profile, name)
      for (let i = 0; i < 12000 && !fs.existsSync(report); i++) await sleep(5)
      return JSON.parse(fs.readFileSync(report, 'utf8'))
    }
    // The driver writes the time of the first painted frame.
    const sample = { app, visible: (await visible).at - at, ready: (await read('report.ready')) - at }
    if (mode !== 'startup') {
      await sleep(2500)
      run.command('mem')
      sample.processes = (await run.next('mem')).processes
      const report = await read('report.json')
      if (report.error) throw new Error(report.error)
      sample.keys = report.keys
      sample.handled = report.handled
      sample.typed = report.typed
      sample.scroll = { p50: report.p50, p95: report.p95, frames: report.frames, scrolled: report.scrolled }
      run.command('mem')
      sample.processesAfter = (await run.next('mem')).processes
    }
    run.command('kill')
    await run.ended
    sample.untouched = digest() === original
    return sample
  }
  const page = await connect(port)
  await page.send('Emulation.setFocusEmulationEnabled', { enabled: true })
  let ready
  for (let attempt = 0; ready === undefined; attempt++) {
    try { ready = await page.evaluate(READY) } catch (error) { if (attempt > 20) throw error; await sleep(10) }
  }
  const sample = { app, visible: (await visible).at - at, ready: ready - at }
  if (mode === 'startup') {
    page.close()
    run.command('kill')
    await run.ended
    return sample
  }
  await sleep(2500)
  const memory = async () => { run.command('mem'); return (await run.next('mem')).processes }
  sample.processes = await memory()
  const state = async (step) => process.env.TRACE && trace(app, step, await page.evaluate('[document.visibilityState, document.hasFocus()].join()'))
  await state('before typing')
  const [x, y] = await page.evaluate(KEYS)
  for (const type of ['mousePressed', 'mouseReleased']) await page.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 })
  await sleep(300)
  await state('clicked')
  for (let i = 0; i < 20; i++) {
    await page.send('Input.dispatchKeyEvent', { type: 'keyDown', text: 'x', key: 'x', code: 'KeyX', windowsVirtualKeyCode: 88 })
    await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: 'x', code: 'KeyX', windowsVirtualKeyCode: 88 })
    await sleep(60)
  }
  await sleep(300)
  await state('typed')
  sample.keys = await page.evaluate('window.__keys')
  sample.typed = await page.evaluate("document.body.innerText.includes('xxxxxxxxxxxxxxxxxxxx')")
  sample.scroll = await page.evaluate(SCROLL)
  await state('scrolled')
  sample.focused = await page.evaluate("document.visibilityState === 'visible' && document.hasFocus()")
  sample.nodes = await page.evaluate("document.querySelectorAll('*').length")
  sample.processesAfter = await memory()
  page.close()
  // The text is unsaved and 1.3.0 would ask about it; closing is covered by integrity.mjs.
  run.command('kill')
  await run.ended
  sample.untouched = digest() === original
  return sample
}

fs.mkdirSync(RESULTS, { recursive: true })
const templates = { electron: await template('electron'), rust: await template('rust') }
const samples = []
for (let pair = -1; pair < Number(pairs); pair++) {
  for (const app of pair % 2 ? ['rust', 'electron'] : ['electron', 'rust']) {
    const sample = await measure(app, templates[app])
    if (pair < 0) continue
    samples.push(sample)
    if (mode === 'startup') continue
    const total = sample.processes.reduce((sum, p) => sum + (p.privateWorkingSet ?? 0), 0) / 1048576
    console.log(app, Math.round(sample.visible), Math.round(sample.ready), `${total.toFixed(0)} MiB`, JSON.stringify(sample.scroll), `keys ${sample.keys.length} typed ${sample.typed} focus ${sample.focused} untouched ${sample.untouched}`)
  }
}
fs.writeFileSync(path.join(RESULTS, `${scenario}-${mode}.json`), JSON.stringify(samples))
