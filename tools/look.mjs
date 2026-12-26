// node look.mjs <file> [--dark] [--source]: opens the proof on the private desktop, types, saves a picture of
// its window to results/ and checks what "--save" wrote. Works on a copy; never on the given file.
import { spawn } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { PROBE, RESULTS, RUST_EXE } from './paths.mjs'

const source = path.resolve(process.argv[2])
const folder = path.join(RESULTS, `look-${process.pid}`)
fs.mkdirSync(folder, { recursive: true })
for (const name of [path.basename(source), 'picture.svg']) {
  const from = path.join(path.dirname(source), name)
  if (fs.existsSync(from)) fs.copyFileSync(from, path.join(folder, name))
}
const copy = path.join(folder, path.basename(source))
const report = path.join(folder, 'report.json')
const child = spawn(PROBE, [RUST_EXE, copy, '--drive', report, '--save', ...process.argv.slice(3)], { stdio: ['pipe', 'pipe', 'inherit'] })
const waiting = []
createInterface({ input: child.stdout }).on('line', (line) => line.startsWith('{"event":"picture"') && waiting.shift()?.())
const picture = (name) => new Promise((resolve) => { waiting.push(resolve); child.stdin.write(`picture ${path.join(folder, name)}\n`) })
const until = async (file) => { for (let i = 0; i < 900 && !fs.existsSync(file); i++) await new Promise((r) => setTimeout(r, 50)) }

await until(report.replace('.json', '.ready'))
await new Promise((resolve) => setTimeout(resolve, 2500))
await picture('open.bmp')
await until(report)
await picture('end.bmp')
child.stdin.write('kill\n')
const result = JSON.parse(fs.readFileSync(report, 'utf8'))
const before = fs.readFileSync(source)
const after = fs.readFileSync(copy)
// Exactly the typed text was inserted at one place: every other byte is the original one.
const typed = Buffer.from('x'.repeat(20))
const at = after.indexOf(typed)
const exact = at >= 0 && Buffer.concat([after.subarray(0, at), after.subarray(at + typed.length)]).equals(before)
console.log(JSON.stringify({ folder, ...result, handled: undefined, exact }))
if (!exact) process.exitCode = 1
