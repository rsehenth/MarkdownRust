// node folders.mjs: the folders of the side panel, the search in them, and what the program does when
// another one changes the open files. Every case has its own folder and profile. The Recycle Bin is not
// tested: it belongs to the person.
import fs from 'node:fs'
import path from 'node:path'
import { rust, sleep } from './launch.mjs'
import { RESULTS } from './paths.mjs'

const base = path.join(RESULTS, 'folders')
const OLD = '# One\n\nThe text before\n'
const NEW = '# One\n\nThe text of another program, with a needle\n'
let failed = 0

/** `steps` run at each `wait:` of the keys, while the program is open. */
async function run(name, { keys, steps = [], side = 'Files', open = ['a.md'], expected }) {
  const folder = path.join(base, name)
  fs.rmSync(folder, { recursive: true, force: true })
  const root = path.join(folder, 'root')
  const profile = path.join(folder, 'profile')
  fs.mkdirSync(path.join(root, 'sub'), { recursive: true })
  fs.mkdirSync(profile)
  fs.writeFileSync(path.join(root, 'a.md'), OLD)
  fs.writeFileSync(path.join(root, 'sub', 'b.md'), 'needle\n\nA needle\n')
  if (open[0] === 'server.log') fs.writeFileSync(path.join(root, 'server.log'), '2026-01-01 10:00:00 INFO one\n2026-01-01 10:00:01 INFO needle\n')
  const settings = { follow_system: false, language: 'en', side, sort_by_name: true, auto_save: false }
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify(settings))
  fs.writeFileSync(path.join(profile, 'session.json'), JSON.stringify({ bounds: [40, 40, 1280, 840], folders: [root], unfolded: [root] }))
  const report = path.join(profile, 'report.json')
  const app = rust('--profile', profile, ...open.map((file) => path.join(root, file)), '--drive', report, '--keys', keys)
  for (const [index, step] of steps.entries()) {
    const mark = path.join(profile, `report.${index}`)
    for (let i = 0; i < 400 && !fs.existsSync(mark); i++) await sleep(50)
    await step(root)
    await sleep(1800)
    fs.rmSync(mark)
  }
  for (let i = 0; i < 400 && !fs.existsSync(report); i++) await sleep(50)
  await app.ask(`picture ${path.join(base, `${name}.bmp`)}`, 'picture')
  await app.ask('kill', 'killed')
  const state = JSON.parse(fs.readFileSync(report, 'utf8'))
  const wrong = Object.entries(expected(state, root)).filter(([, [is, wanted]]) => JSON.stringify(is) !== JSON.stringify(wanted))
  failed += wrong.length > 0
  console.log(wrong.length ? 'FAILED' : 'ok', name, ...wrong.map(([what, [is, wanted]]) => `\n  ${what}: ${JSON.stringify(is)}\n  wanted: ${JSON.stringify(wanted)}`))
}

const write = (name, text) => (root) => fs.writeFileSync(path.join(root, name), text)
const tab = ({ tabs, active }) => { const { text, dirty, changed, missing } = tabs[active]; return { text, dirty, changed, missing } }
const TREE = ['0 Root root', '1 Folder sub', '1 File a.md']
const typed = OLD.replace(/\n$/, 'mine\n')

const cases = {
  'changed-clean': { keys: 'ctrl-end wait:0', steps: [write('a.md', NEW)],
    expected: (s) => ({ tab: [tab(s), { text: NEW, dirty: false, changed: false, missing: false }] }) },
  'changed-undo': { keys: 'ctrl-end wait:0 ctrl-z', steps: [write('a.md', NEW)],
    expected: (s) => ({ tab: [tab(s), { text: OLD, dirty: true, changed: false, missing: false }] }) },
  'changed-dirty': { keys: 'ctrl-end left type:mine wait:0 click:1034,81', steps: [write('a.md', NEW)],
    expected: (s, root) => ({ tab: [tab(s), { text: typed, dirty: true, changed: true, missing: false }], disk: [fs.readFileSync(path.join(root, 'a.md'), 'utf8'), NEW] }) },
  removed: { keys: 'ctrl-end wait:0', steps: [(root) => fs.rmSync(path.join(root, 'a.md'))],
    expected: (s) => ({ tab: [tab(s), { text: OLD, dirty: true, changed: true, missing: true }], tree: [s.tree, TREE.slice(0, 2)] }) },
  'removed-and-back': { keys: 'ctrl-end wait:0 wait:1', steps: [(root) => fs.renameSync(path.join(root, 'a.md'), path.join(root, 'x.png')), (root) => fs.renameSync(path.join(root, 'x.png'), path.join(root, 'a.md'))],
    expected: (s) => ({ tab: [tab(s), { text: OLD, dirty: false, changed: false, missing: false }], tree: [s.tree, TREE] }) },
  // As programs do that save by writing another file in the place of the old one.
  replaced: { keys: 'ctrl-end wait:0', steps: [async (root) => { fs.rmSync(path.join(root, 'a.md')); await sleep(400); write('a.md', NEW)(root) }],
    expected: (s) => ({ tab: [tab(s), { text: NEW, dirty: false, changed: false, missing: false }] }) },
  'tree-follows': { keys: 'wait:0', steps: [(root) => { write('c.md', '')(root); write('d.png', '')(root); fs.mkdirSync(path.join(root, 'new')) }],
    expected: (s) => ({ tree: [s.tree, ['0 Root root', '1 Folder new', '1 Folder sub', '1 File a.md', '1 File c.md']] }) },
  'new-file': { keys: 'rclick:100,120 click:150,138 type:first enter',
    expected: (s, root) => ({ tree: [s.tree, [...TREE, '1 File first.md']], disk: [fs.existsSync(path.join(root, 'first.md')), true], open: [s.tabs.map((tab) => tab.name), ['a.md', 'first.md']] }) },
  rename: { keys: 'rclick:100,172 click:150,190 type:z enter',
    expected: (s, root) => ({ tree: [s.tree, ['0 Root root', '1 Folder sub', '1 File z.md']], disk: [fs.readFileSync(path.join(root, 'z.md'), 'utf8'), OLD], open: [s.tabs[0].name, 'z.md'], tab: [tab(s), { text: OLD, dirty: false, changed: false, missing: false }] }) },
  // The filter stays while the log grows.
  'log-grows': { open: ['server.log'], keys: 'wait:0 ctrl-f type:needle wait:1', steps: [() => {}, (root) => fs.appendFileSync(path.join(root, 'server.log'), '2026-01-01 10:00:02 ERROR second needle\n')],
    expected: (s) => ({ mode: [s.tabs[0].mode, 'LogAnalysis'], log: [s.log, 2], changed: [s.tabs[0].changed, false] }) },
  search: { side: 'Contents', keys: 'ctrl-shift-f type:needle enter wait:0 click:120,238', steps: [() => {}],
    expected: (s) => ({ found: [s.found, ['b.md 2']], open: [s.tabs[s.active].name, 'b.md'], caret: [s.tabs[s.active].caret, 10] }) },
}
const wanted = process.argv.slice(2)
const queue = wanted.length ? wanted : Object.keys(cases)
await Promise.all(Array.from({ length: 4 }, async () => {
  for (let name; (name = queue.shift());) await run(name, cases[name])
}))
process.exitCode = failed ? 1 : 0
