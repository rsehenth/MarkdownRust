// Deterministic fictitious documents. Prints the SHA-256 of each file.
import fs from 'node:fs'
import path from 'node:path'
import { createHash } from 'node:crypto'
import { FIXTURES } from './paths.mjs'

const words = 'amber binder cobalt draft ember fable garnet harbor indigo jasper kernel ledger marble nectar orbit paper quartz river slate timber umber velvet willow yarrow zephyr'.split(' ')
let seed = 42
const rnd = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n
const sentence = (n) => Array.from({ length: n }, () => words[rnd(words.length)]).join(' ')

const small = `# Small document\n\nA **short** paragraph with \`code\` and a [link](https://example.com).\n\n- one\n- two\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n\`\`\`js\nconst x = 1\n\`\`\`\n`

let large = '# Large document\n\n'
for (let i = 1; i < 2000; i++) {
  large += `## Section ${i}\n\n${sentence(40)}. **${sentence(3)}** and \`${words[rnd(25)]}\`.\n\n`
  if (i % 5 === 0) large += `- ${sentence(8)}\n- ${sentence(8)}\n- ${sentence(8)}\n\n`
  if (i % 20 === 0) large += `\`\`\`js\nfunction f${i}(a, b) {\n  return a + b * ${i}\n}\n\`\`\`\n\n`
  if (i % 40 === 0) large += `| name | value |\n| ---- | ----- |\n| ${words[rnd(25)]} | ${i} |\n| ${words[rnd(25)]} | ${i * 2} |\n\n`
  if (i % 3 === 0) large += `${sentence(45)}.\n\n`
}

const levels = ['INFO', 'DEBUG', 'WARN', 'ERROR', 'TRACE']
const log = (n) => Array.from({ length: n }, (_, i) => {
  const t = new Date(Date.UTC(2026, 0, 1) + i * 137).toISOString()
  return `${t} [${levels[rnd(5)]}] service-${rnd(9)} request=${100000 + i} ${sentence(7)}`
}).join('\n') + '\n'

const files = {
  'empty.md': '',
  'small.md': small,
  'large.md': large,
  'log-10k.log': log(10_000),
  'log-100k.log': log(100_000),
  'text-10k.txt': Array.from({ length: 10_000 }, (_, i) => `${i + 1} ${sentence(9)}`).join('\n') + '\n',
  'crlf.md': small.replaceAll('\n', '\r\n'),
  'bom.md': '\ufeff' + small,
  'nofinal.md': small.trimEnd()
}
fs.mkdirSync(FIXTURES, { recursive: true })
for (const [name, body] of Object.entries(files)) {
  const buffer = Buffer.from(body, 'utf8')
  fs.writeFileSync(path.join(FIXTURES, name), buffer)
  console.log(name, buffer.length, createHash('sha256').update(buffer).digest('hex').slice(0, 16))
}
