// node screenreader.mjs <file> [electron]: prints what Windows gives a screen reader for a document.
import fs from 'node:fs'
import path from 'node:path'
import { connect } from './cdp.mjs'
import { copyInto, electron, rust, sleep } from './launch.mjs'
import { RESULTS } from './paths.mjs'

const [file, app = 'rust'] = process.argv.slice(2)
const folder = path.join(RESULTS, `uia-${app}-${process.pid}`)
const copy = copyInto(folder, path.resolve(file))
const run = app === 'electron' ? electron(copy, 9611, ['--force-renderer-accessibility']) : rust(copy)
await run.next('visible')
if (app === 'electron') {
  const page = await connect(9611)
  await sleep(4000)
  await page.evaluate(`document.querySelector('.mu-container p, .mu-container').click()`)
}
await sleep(1500)
await run.ask('uia 5', 'uia') // The first question turns the accessibility tree on.
await sleep(1500)
const report = await run.ask('uia 600', 'uia')
await run.ask(`picture ${path.join(folder, 'window.bmp')}`, 'picture')
await run.ask('kill', 'killed')
fs.writeFileSync(path.join(folder, 'uia.json'), JSON.stringify(report))
const { nodes, lines = [], ...rest } = report
console.log(folder)
for (const [depth, kind, name, level] of nodes) console.log(' '.repeat(depth) + kind + (name ? ` "${name}"` : '') + (level ? ` level ${level}` : ''))
console.log('--- lines: [text, style, rectangles]')
for (const line of lines) console.log(JSON.stringify(line))
console.log(JSON.stringify(rest))
