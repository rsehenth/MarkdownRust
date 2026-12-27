// node flows.mjs [name...]: quick insert, tables and the formatting panel used with mouse and keys in the real
// window, on the private desktop. Compares the text, the saved bytes and the text after opening the file again.
// `--pictures` also saves what the window shows at each `wait:` in results/flows.
import fs from 'node:fs'
import path from 'node:path'
import { rust, sleep } from './launch.mjs'
import { RESULTS } from './paths.mjs'

const A = 'click:1159,17'
const BOLD = 'click:1050,153'
const ITALIC = 'click:1086,153'
const table = 'Intro\n\n| A one | B two |\n| --- | --- |\n| c | d |\n\nEnd\n'
const bar = '```mermaid\nflowchart LR\n  A --> B\n```'
const empty = '|  |  |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |'
// [name, text, keys, expected text, settings]. The place of each menu line is its position in `slash_items`.
const block = (name, line, made) => [`insert-${name}`, 'Before\n\n\n\nAfter\n', `down down type:/ ${'down '.repeat(line)}wait:menu enter type:abc wait:done ctrl-s`, `Before\n\n${made}\n\nAfter\n`]
const diagram = (name, line, made) => [`insert-${name}`, 'Before\n\n\n\nAfter\n', `down down type:/ ${'down '.repeat(line)}enter wait:source ctrl-end wait:drawn ctrl-s`, `Before\n\n${made}\n\nAfter\n`]
const CASES = [
  ...['# ', '## ', '### ', '#### ', '##### ', '###### '].map((mark, i) => block(`h${i + 1}`, i, `${mark}abc`)),
  block('list', 6, '- abc'),
  block('ordered', 7, '1. abc'),
  block('task', 8, '- [ ] abc'),
  block('quote', 9, '> abc'),
  block('rule', 10, '---\n\nabc'),
  block('table', 11, empty.replace('|  |', '| abc |')),
  block('code', 12, '```\nabc\n```'),
  block('math', 13, '$$\nabc\n$$'),
  ...['NOTE', 'TIP', 'IMPORTANT', 'WARNING', 'CAUTION'].map((name, i) => block(name.toLowerCase(), 14 + i, `> [!${name}]\n> abc`)),
  diagram('mermaid', 19, bar),
  diagram('flowchart', 20, '```flowchart\nst=>start: Start\ne=>end: End\nst->e\n```'),
  diagram('sequence', 21, '```sequence\nAlice->Bob: Hello\nBob-->>Alice: OK\n```'),
  diagram('vega', 22, '```vega-lite\n{\n  "data": {"values": [{"x": "A", "y": 10}, {"x": "B", "y": 25}]},\n  "mark": "bar",\n  "encoding": {"x": {"field": "x"}, "y": {"field": "y"}}\n}\n```'),
  // By mouse, in Portuguese, with a byte order mark and CRLF; cells by Tab and click, a new row, undo and redo.
  ['table-mouse', '\ufeffAntes çã\r\n\r\n\r\n\r\nDepois\r\n', 'down down type:/tabela wait:menu click:360,226 type:Nome tab type:Idade tab type:Cidade tab type:Ana tab type:a|b click:290,217 type:X ctrl-enter type:Nova wait:done ctrl-z ctrl-z ctrl-y ctrl-y ctrl-s',
    '\ufeffAntes çã\r\n\r\n| Nome | Idade | Cidade |\r\n| --- | --- | --- |\r\n| AXna | a\\|b |  |\r\n| Nova |  |  |\r\n|  |  |  |\r\n\r\nDepois\r\n', { language: 'pt' }],
  ['undo-insert', 'Hi\n\nBye\n', 'end enter type:/tab enter type:abc ctrl-z ctrl-z ctrl-z ctrl-z', 'Hi\n\nBye\n'],
  ['slash-in-text', 'Hello', 'end space type:/tab enter type:x', 'Hello /tab\n\nx'],
  ['slash-escape', '', 'type:/ escape type:x', '/x'],
  ['accents', '', 'type:/codigo enter type:x', '```\nx\n```\n', { language: 'pt' }],
  ['near-the-end', 'x\n\n'.repeat(40), 'ctrl-end type:/ wait:menu escape backspace', 'x\n\n'.repeat(40)],
  ['heading-link', '# My [x] plan\n\n## Same\n\n## Same\n\nsee ', 'ctrl-end type:@sa down wait:menu enter', '# My [x] plan\n\n## Same\n\n## Same\n\nsee [Same](#same-1)'],
  ['link-escaped', '# My [x] plan\n\nsee ', 'ctrl-end type:@my enter', '# My [x] plan\n\nsee [My \\[x\\] plan](#my-x-plan)'],
  // The formatting panel.
  ['panel-open-close', 'Hello', `${A} wait:open ${A} wait:closed`, 'Hello'],
  ['panel-focus-layout', 'Hello', `${A} wait:open`, 'Hello', { layout: 'Focus' }],
  ['panel-log', 'Hello', `click:1050,17 ${A} wait:open`, 'Hello'],
  ['panel-caret', 'Hello world', `right ${A} ${BOLD}`, '**Hello** world'],
  ['panel-selection', 'Hello world', `ctrl-shift-right ${A} ${BOLD} ${ITALIC} wait:both`, '***Hello*** world'],
  ['panel-lines', 'One\n\nTwo\n', `ctrl-a ${A} ${BOLD} ${ITALIC} wait:both ${BOLD}`, '*One*\n\n*Two*\n'],
  ['panel-undo', 'One\n\nTwo\n', `ctrl-a ${A} ${BOLD} click:1050,250 ctrl-z ctrl-z`, 'One\n\nTwo\n'],
  ['panel-heading', 'Hello', `right ${A} click:1105,181 wait:on click:1105,181`, 'Hello'],
  ['panel-table', 'Hello', `right ${A} click:1050,319 type:x wait:done`, `Hello\n\n${empty.replace('|  |', '| x |')}\n`],
  // Headings stay off in a table; bold goes to the word in the cell.
  ['panel-in-table', table, `down down ${A} wait:off click:1086,181 ${BOLD} wait:done`, table.replace('A one', '**A** one')],
  ['panel-in-code', '```\nabc\n```\n', `down ${A} wait:off ${BOLD} click:1086,181`, '```\nabc\n```\n'],
  // Clicking a drawing shows its source; leaving draws it again.
  ['diagram-click', `Text\n\n${bar}\n\nEnd\n`, 'wait:drawn click:360,170 wait:source down end type:x wait:typed ctrl-end wait:again', `Text\n\n${bar.replace('A --> B', 'A --> Bx')}\n\nEnd\n`],
  ['diagram-keys', `Text\n\n${bar}\n\nEnd\n`, 'down down type:x ctrl-end', `Text\n\n${bar.replace('flow', 'xflow')}\n\nEnd\n`],
  ['diagram-from-below', `Text\n\n${bar}\n\nEnd\n`, 'ctrl-end up up up type:x', null],
  // Automatic pairs.
  ['pairs', '', "type:don't space type:(x) type:[ backspace type:!", "don't (x)!"],
  ['pairs-selection', 'word', 'ctrl-a type:(', '(word)'],
]

const pictures = process.argv.includes('--pictures')
const wanted = process.argv.slice(2).filter((name) => !name.startsWith('--'))
const known = CASES.map(([name]) => name)
for (const name of wanted) if (!known.includes(name)) throw new Error(`No case "${name}"`)
const base = path.join(RESULTS, 'flows')

async function run(folder, file, settings, keys) {
  const profile = path.join(folder, 'profile')
  fs.rmSync(profile, { recursive: true, force: true })
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ follow_system: false, dark: false, language: 'en', outline: false, ...settings }))
  const report = path.join(profile, 'report.json')
  const app = rust('--profile', profile, file, '--drive', report, '--keys', keys)
  const until = async (name) => {
    for (let i = 0; i < 600 && !fs.existsSync(name); i++) await sleep(30)
    if (!fs.existsSync(name)) throw new Error(`no ${path.basename(name)}`)
  }
  try {
    for (const [, mark] of keys.matchAll(/wait:(\S+)/g)) {
      await until(path.join(profile, `report.${mark}`))
      if (pictures) await app.ask(`picture ${path.join(folder, `${mark}.bmp`)}`, 'picture')
      fs.rmSync(path.join(profile, `report.${mark}`))
    }
    await until(report)
    return JSON.parse(fs.readFileSync(report, 'utf8')).tabs[0].text
  } finally {
    await app.ask('kill', 'killed')
  }
}

let failed = 0
async function check([name, text, keys, expected, settings]) {
  const folder = path.join(base, name)
  fs.mkdirSync(folder, { recursive: true })
  const file = path.join(folder, 'document.md')
  fs.writeFileSync(file, text)
  const plain = (value) => value.replace(/^\ufeff/, '').replaceAll('\r\n', '\n')
  const problems = []
  try {
    const shown = await run(folder, file, settings, keys)
    // Without a fixed text, the edit only has to be inside the block.
    if (expected === null ? shown === text || !/```mermaid[^]*x[^]*```\n\nEnd\n$/.test(shown) : shown !== plain(expected)) problems.push(['shown', shown])
    if (keys.split(' ').includes('ctrl-s')) {
      const saved = fs.readFileSync(file, 'utf8')
      if (saved !== expected) problems.push(['saved', saved])
      const again = await run(folder, file, settings, 'right')
      if (again !== plain(expected)) problems.push(['reopened', again])
    }
  } catch (error) {
    problems.push(['error', error.message])
  }
  failed += problems.length > 0
  console.log(problems.length ? 'FAILED' : 'ok', name, ...problems.map((p) => JSON.stringify(p)))
}

const queue = CASES.filter(([name]) => !wanted.length || wanted.includes(name))
const count = queue.length
await Promise.all(Array.from({ length: 6 }, async () => { while (queue.length) await check(queue.shift()) }))
console.log(`${count - failed} of ${count} as expected`)
process.exitCode = failed ? 1 : 0
