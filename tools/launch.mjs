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

/** This program, never with the person's own profile: without `--profile` or `--drive` it gets a new one. */
export const rust = (...args) => launch([RUST_EXE, ...args,
  ...(args.includes('--profile') || args.includes('--drive') ? [] : ['--profile', path.join(RESULTS, 'profiles', `${process.pid}-${Date.now()}`)])])
