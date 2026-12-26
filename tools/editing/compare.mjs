// node editing/compare.mjs [filter]: the same keys in Muya, inside the published 1.3.0, and in Markdown Rust.
// Writes results/editing.json and docs/STAGE-01.md. Nothing goes through the clipboard.
import fs from 'node:fs'
import path from 'node:path'
import { connect } from '../cdp.mjs'
import { electron, rust, sleep } from '../launch.mjs'
import { RESULTS, ROOT } from '../paths.mjs'
import all from './cases.mjs'

const filter = process.argv[2]
const cases = all.filter(({ group, name }) => !filter || `${group} ${name}`.includes(filter))
const folder = path.join(RESULTS, `editing-${process.pid}`)
fs.mkdirSync(folder, { recursive: true })
const document = path.join(folder, 'cases.md')
fs.writeFileSync(document, 'x\n')

async function inRust() {
  const input = path.join(folder, 'cases.json')
  fs.writeFileSync(input, JSON.stringify(cases.map(({ text, at, before, keys }) => {
    const index = text.indexOf(at) + (before ? 0 : at.length)
    return { text, caret: Buffer.byteLength(text.slice(0, index)), keys }
  })))
  const report = path.join(folder, 'rust.json')
  const run = rust(document, '--drive', report, '--cases', input)
  await run.next('visible')
  while (!fs.existsSync(report)) await sleep(100)
  await run.ask('kill', 'killed')
  const result = JSON.parse(fs.readFileSync(report, 'utf8'))
  if (result.error) throw new Error(result.error)
  return result.map(({ text }) => text)
}

const CODES = { enter: 13, backspace: 8, delete: 46, tab: 9, up: 38, down: 40, left: 37, right: 39, home: 36, end: 35 }
const NAMES = { up: 'ArrowUp', down: 'ArrowDown', left: 'ArrowLeft', right: 'ArrowRight' }
const COMMANDS = { 'ctrl-b': `format('strong')`, 'ctrl-i': `format('em')`, 'ctrl-z': 'undo()', 'ctrl-shift-z': 'redo()', 'ctrl-a': 'selectAll()' }

async function inMuya() {
  const run = electron(document, 9612)
  await run.next('visible')
  const page = await connect(9612)
  await page.evaluate(`new Promise((resolve) => { const look = () => {
    const dom = [...document.querySelectorAll('.mu-container *')].find((e) => e.__MUYA_BLOCK__?.muya)
    if (dom) { window.muya = dom.__MUYA_BLOCK__.muya; resolve() } else setTimeout(look, 50) }; look() })`)
  await sleep(1500)
  const press = async (name) => {
    if (COMMANDS[name]) return page.evaluate(`void muya.${COMMANDS[name]}`)
    if (name.startsWith('type:')) {
      for (const char of name.slice(5)) {
        if (char < '\x7f') {
          // A sign's character code is another key's virtual code: "(" would be the down arrow.
          const event = { key: char, text: char, windowsVirtualKeyCode: /[a-z0-9 ]/i.test(char) ? char.toUpperCase().charCodeAt(0) : 0 }
          await page.send('Input.dispatchKeyEvent', { type: 'keyDown', ...event })
          await page.send('Input.dispatchKeyEvent', { type: 'keyUp', key: char, windowsVirtualKeyCode: event.windowsVirtualKeyCode })
        } else await page.send('Input.insertText', { text: char })
        await sleep(15)
      }
      return
    }
    if (name.startsWith('ime:')) {
      const steps = name.slice(4).split('|')
      const result = steps.pop()
      for (const text of steps) await page.send('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length })
      return page.send('Input.insertText', { text: result })
    }
    const parts = name.split('-')
    const key = parts.pop()
    const modifiers = parts.reduce((sum, part) => sum + { alt: 1, ctrl: 2, shift: 8 }[part], 0)
    const event = { key: NAMES[key] ?? key[0].toUpperCase() + key.slice(1), code: NAMES[key] ?? key[0].toUpperCase() + key.slice(1), windowsVirtualKeyCode: CODES[key], modifiers }
    await page.send('Input.dispatchKeyEvent', { type: 'keyDown', ...event, ...(key === 'enter' ? { text: '\r' } : {}) })
    await page.send('Input.dispatchKeyEvent', { type: 'keyUp', ...event })
  }
  const results = []
  for (const { text, at, before, keys } of cases) {
    try {
      const placed = await page.evaluate(`(() => {
        muya.setContent(${JSON.stringify(text)}); muya.clearHistory()
        const at = ${JSON.stringify(at)}
        const blocks = [...muya.domNode.querySelectorAll('*')].map((e) => e.__MUYA_BLOCK__).filter((b) => typeof b?.text === 'string' && b.setCursor)
        const block = blocks.find((b) => b.text.includes(at) && (at || !b.text))
        if (!block) return false
        const offset = block.text.indexOf(at) + ${before ? 0 : 'at.length'}
        muya.domNode.focus(); block.setCursor(offset, offset, true)
        return true })()`)
      if (!placed) { results.push(null); continue }
      await sleep(30)
      for (const key of keys) { await press(key); await sleep(50) }
      results.push(await page.evaluate('muya.getMarkdown()'))
    } catch (error) { results.push(`error: ${error.message}`) }
  }
  await run.ask('kill', 'killed')
  return results
}

const [muya, native] = await Promise.all([inMuya(), inRust()])
// 1.3.0 aligns the columns of a table it touched; Markdown Rust leaves the bytes alone.
const plain = (text) => text?.trimEnd().replace(/^\|.*$/gm, (row) => row.replace(/-+/g, '-').replace(/ +/g, ' '))
const rows = cases.map((item, i) => ({ ...item, muya: muya[i], rust: native[i], same: plain(muya[i]) === plain(native[i]) }))
fs.writeFileSync(path.join(RESULTS, 'editing.json'), JSON.stringify(rows, null, 1))
console.log(`${rows.filter((row) => row.same).length} of ${rows.length} identical`)
for (const { group, name, muya, rust, same } of rows) if (!same) console.log(`${group}: ${name}\n   1.3.0 ${JSON.stringify(muya)}\n   Rust  ${JSON.stringify(rust)}`)
