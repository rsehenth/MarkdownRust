// node session.mjs: ends the program by force with unsaved text and checks what the next start brings back.
// Invented documents, a disposable profile and the private desktop.
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { rust, sleep } from './launch.mjs'
import { RESULTS } from './paths.mjs'

const folder = path.join(RESULTS, `session-${process.pid}`)
let profile
function use(name) {
  profile = path.join(folder, name)
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'settings.json'), '{"follow_system":false,"language":"en"}')
}
use('profile')
const files = {
  'plan.md': Buffer.from('# Plan\n\nFirst line.\n'),
  // A byte order mark, Windows line ends and no final one.
  'notas.md': Buffer.from('\ufeff# Notas\r\n\r\nLinha com a\u00e7\u00e3o.'),
  'latin.md': Buffer.from('# Relat\u00f3rio\r\n\r\nA\u00e7\u00e3o, cora\u00e7\u00e3o e p\u00e3o para a reuni\u00e3o de amanh\u00e3.\r\n', 'latin1'),
}
const at = (name) => path.join(folder, name)
for (const [name, bytes] of Object.entries(files)) fs.writeFileSync(at(name), bytes)

let runs = 0
async function run(names, keys, end = ['kill', 'killed']) {
  const report = path.join(folder, `report-${++runs}.json`)
  const program = rust(...names.map(at), '--profile', profile, '--drive', report, '--keys', keys)
  for (let i = 0; i < 400 && !fs.existsSync(report); i++) await sleep(50)
  const state = JSON.parse(fs.readFileSync(report, 'utf8'))
  await program.ask(...end)
  return state
}
const text = (state, name) => state.tabs.find((tab) => tab.name === name)

let state = await run(Object.keys(files), 'ctrl-2 ctrl-end type:RESTORED ctrl-3 ctrl-end type:TAMB\u00c9M ctrl-t type:draft ctrl-2')
assert.equal(state.tabs.length, 4)
for (const [name, bytes] of Object.entries(files)) assert.deepEqual(fs.readFileSync(at(name)), bytes, `${name} was written without a save`)

state = await run([], 'ctrl-1 ctrl-3 ctrl-4 ctrl-2')
assert.deepEqual(state.tabs.map((tab) => tab.dirty), [false, true, true, true])
assert.equal(state.active, 1)
assert.ok(text(state, 'notas.md').text.endsWith('RESTORED'))
assert.ok(text(state, 'latin.md').text.endsWith('TAMB\u00c9M'))
assert.ok(state.tabs[3].text.includes('draft'))

// Saving keeps the encoding, the mark and the line ends. Text typed below a paragraph starts another one.
state = await run([], 'ctrl-2 ctrl-s ctrl-3 ctrl-s')
assert.deepEqual(fs.readFileSync(at('notas.md')), Buffer.concat([files['notas.md'], Buffer.from('RESTORED')]))
assert.deepEqual(fs.readFileSync(at('latin.md')), Buffer.concat([files['latin.md'], Buffer.from('\r\nTAMB\u00c9M', 'latin1')]))
assert.deepEqual(fs.readFileSync(at('plan.md')), files['plan.md'])
state = await run([], '')
assert.deepEqual(state.tabs.map((tab) => tab.dirty), [false, false, false, true])

// A normal end keeps the reading position. A new profile, because unsaved text would ask before closing.
use('second')
fs.writeFileSync(at('long.md'), '# Long\n\n' + Array.from({ length: 300 }, (_, i) => `Paragraph ${i}.\n\n`).join(''))
const { scrolled } = await run(['long.md'], 'ctrl-end', ['close', 'closed'])
state = await run([], '')
assert.equal(state.tabs[state.active].name, 'long.md')
assert.ok(scrolled > 1000 && Math.abs(state.scrolled - scrolled) < 60, `was at ${scrolled}, came back at ${state.scrolled}`)

// Another program changed the file while the text here was not saved: it stays as the other program left it.
await run(['plan.md'], 'ctrl-end type:MINE')
fs.writeFileSync(at('plan.md'), 'THEIRS\n')
state = await run([], 'ctrl-2 ctrl-s')
assert.equal(fs.readFileSync(at('plan.md'), 'utf8'), 'THEIRS\n')
assert.ok(state.tabs[1].dirty && state.tabs[1].text.includes('MINE'))
console.log(`session: ${runs} runs, all as expected`)
