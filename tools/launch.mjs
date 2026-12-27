// Opens a program on the private desktop through the probe and talks to it.
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { ELECTRON_EXE, PROBE, PROFILES, RESULTS, RUST_EXE } from './paths.mjs'

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

export function launch(args) {
  const child = spawn(PROBE, args, { stdio: ['pipe', 'pipe', 'inherit'] })
  const events = []
  let wake = () => {}
  createInterface({ input: child.stdout }).on('line', (line) => {
    if (line.startsWith('{"event"')) { events.push(JSON.parse(line)); wake() }
  })
  child.once('exit', () => { events.push({ event: 'ended' }); wake() })
  const next = async (name) => {
    for (;;) {
      const at = events.findIndex((event) => event.event === name || event.event === 'ended')
      if (at >= 0) {
        if (events[at].event !== name) throw new Error(`The program ended before "${name}"`)
        return events.splice(at, 1)[0]
      }
      await new Promise((resolve) => { wake = resolve })
    }
  }
  return { next, ask: (command, answer) => { child.stdin.write(`${command}\n`); return next(answer) } }
}

/** Copies the document and its pictures into a new folder: the given file is never opened. */
export function copyInto(folder, file) {
  fs.mkdirSync(folder, { recursive: true })
  for (const name of [path.basename(file), 'picture.svg']) {
    const from = path.join(path.dirname(file), name)
    if (fs.existsSync(from)) fs.copyFileSync(from, path.join(folder, name))
  }
  return path.join(folder, path.basename(file))
}

/** The published 1.3.0 with a new, disposable profile. */
export function electron(file, port, extra = []) {
  const profile = path.join(PROFILES, `rust-${process.pid}-${port}`)
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'welcome-state.json'), '{"version":"1.3.0"}')
  return launch([ELECTRON_EXE, `--remote-debugging-port=${port}`, '--disable-features=CalculateNativeWinOcclusion', ...extra, '--user-data-dir', profile, file])
}

/** Marks the Welcome Board and the news as seen, so they do not cover what is measured. */
function newProfile() {
  const profile = path.join(RESULTS, 'profiles', `${process.pid}-${Date.now()}`)
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'guide.json'), '{"version":"999.0.0"}')
  return profile
}

/** This program, never with the person's own profile: without `--profile` or `--drive` it gets a new one. */
export const rust = (...args) => launch([RUST_EXE, ...args,
  ...(args.includes('--profile') || args.includes('--drive') ? [] : ['--profile', newProfile()])])

/** Runs `keys` in a window with this profile. Every `wait:name` calls `steps[name](state, app)` before it goes
 * on; the answer has the last state. The window stays open for `app`. */
export async function drive(profile, { exe = RUST_EXE, files = [], keys = '', flags = [], steps = {}, report: own = 'report' } = {}) {
  fs.mkdirSync(profile, { recursive: true })
  const report = path.join(profile, `${own}.json`)
  fs.rmSync(report, { force: true })
  const app = launch([exe, '--profile', profile, ...files, '--drive', report, '--keys', keys, ...flags])
  const read = async (file) => {
    for (let i = 0; i < 1000 && !fs.existsSync(file); i++) await sleep(30)
    if (!fs.existsSync(file)) throw new Error(`no ${path.basename(file)}`)
    for (let i = 0; ; i++) {
      try { return JSON.parse(fs.readFileSync(file, 'utf8')) } catch (error) { if (i > 20) throw error; await sleep(20) }
    }
  }
  try {
    for (const [, name] of keys.matchAll(/wait:(\S+)/g)) {
      const mark = path.join(profile, `${own}.${name}`)
      const state = await read(mark)
      await steps[name]?.(state, app)
      fs.rmSync(mark)
    }
    const state = await read(report)
    if (state.error) throw new Error(state.error)
    return { app, state }
  } catch (error) {
    await app.ask('kill', 'killed').catch(() => {})
    throw error
  }
}

/** Runs the cases six at a time and prints what differs. A case gets its own empty folder and `same(what, got, expected)`. */
export async function runCases(name, cases) {
  const wanted = process.argv.slice(2)
  const queue = Object.entries(cases).filter(([own]) => !wanted.length || wanted.includes(own))
  const count = queue.length
  let failed = 0
  const one = async ([own, run]) => {
    const folder = path.join(RESULTS, name, own)
    fs.rmSync(folder, { recursive: true, force: true, maxRetries: 5 })
    fs.mkdirSync(folder, { recursive: true })
    const problems = []
    const same = (what, got, expected) => { if (JSON.stringify(got) !== JSON.stringify(expected)) problems.push(`${what}: ${JSON.stringify(got)} instead of ${JSON.stringify(expected)}`) }
    try { await run(folder, same) } catch (error) { problems.push(error.message) }
    failed += problems.length > 0
    console.log(problems.length ? 'FAILED' : 'ok', own, ...problems.map((problem) => `\n    ${problem}`))
  }
  await Promise.all(Array.from({ length: 6 }, async () => { while (queue.length) await one(queue.shift()) }))
  // A case that failed may leave its server open, which would keep this process alive.
  process.stdout.write(`${count - failed} of ${count} as expected\n`, () => process.exit(count && !failed ? 0 : 1))
}
