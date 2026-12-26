// node nvda.mjs <file> <folder of a portable NVDA>: a real screen reader reads the document.
// NVDA runs on the private desktop with a disposable configuration and no sound, and leaves the
// "screen reader in use" flag of Windows alone. What it would say is taken from its log.
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { copyInto, rust, sleep } from './launch.mjs'
import { PROBE, RESULTS, ROOT } from './paths.mjs'

const [file, nvda] = process.argv.slice(2)
const folder = path.join(RESULTS, `nvda-${process.pid}`)
const copy = copyInto(folder, path.resolve(file))
const config = path.join(folder, 'config')
fs.mkdirSync(path.join(config, 'scratchpad/globalPlugins'), { recursive: true })
fs.copyFileSync(path.join(ROOT, 'tools/nvda/markdownRust.py'), path.join(config, 'scratchpad/globalPlugins/markdownRust.py'))
fs.writeFileSync(path.join(config, 'nvda.ini'), `schemaVersion = 11
[general]
	language = en
	showWelcomeDialogAtStartup = False
	playStartAndExitSounds = False
	saveConfigurationOnExit = False
	askToExit = False
[update]
	autoCheck = False
	startupNotification = False
	askedAllowUsageStats = True
[speech]
	synth = silence
[debugLog]
	UIA = ${!!process.env.UIA_DEBUG}
[development]
	enableScratchpadDir = True
`)
const log = path.join(folder, 'nvda.log')
const app = rust(copy, '--drive', path.join(folder, 'report.json'), '--play', process.env.PLAY ?? 'down down down down right right shift-right shift-right a down')
await app.next('visible')
await sleep(1500)
console.log(JSON.stringify(await app.ask('focus', 'focus')))
const reader = spawn(PROBE, ['--run', path.join(path.resolve(nvda), 'nvda.exe'), '--minimal', '--no-sr-flag', `--config-path=${config}`, `--log-file=${log}`, `--log-level=${process.env.UIA_DEBUG ? 10 : 12}`],
  { stdio: 'inherit', env: { ...process.env, MR_WINDOW: `${path.basename(file)} - Markdown Rust` } })
const report = path.join(folder, 'report.json')
for (let i = 0; i < 90 && !fs.existsSync(report); i++) await sleep(500)
await sleep(500)
await app.ask('kill', 'killed')
spawn(PROBE, ['--run', path.join(path.resolve(nvda), 'nvda.exe'), '--quit', '--no-sr-flag', `--config-path=${config}`], { stdio: 'ignore' })
await new Promise((resolve) => reader.once('exit', resolve))
const text = fs.readFileSync(log, 'utf8')
console.log(folder)
for (const entry of text.split(/\r?\n(?=[A-Z]+ - )/)) {
  const [head, ...body] = entry.split(/\r?\n/)
  const line = body.join(' ').trim()
  if (/^(ERROR|CRITICAL)/.test(head)) console.log('!!', head.slice(0, 160), line.slice(0, 600))
  else if (line.startsWith('MR ') || line.startsWith('Speaking')) console.log(line)
}
