// node fuzz.mjs <count> <seed>: random log-like lines, original against the built port. Independent of the tool.
import { createRequire } from 'node:module'
import { isDeepStrictEqual } from 'node:util'
import * as original from './unit/facade.ts'
const port = createRequire(import.meta.url)('./unit/rust/facade-rs/index.cjs')

const [count, start] = process.argv.slice(2).map(Number)
let seed = start
const next = (n) => { seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0; return Math.floor(seed / 4294967296 * n) }
const pick = (list) => list[next(list.length)]
const words = 'FATAL CRITICAL crítico ERROR error Err SEVERE erro FAIL failed Failure WARN Warning skip SKIPPED atenção AVISO SUCCESS ok OK Done concluído PASS Passed INFO notice informação DEBUG debug TRACE panic alert Error Exception s\u212aip pa\u017fs'.split(' ')
const pieces = [
  () => pick(words), () => pick(words), () => pick(words),
  () => pick(['2026-03-01', '01/03/2026', '2026/03/01', '01.03.2026', 'Mar  1', 'mar 12']),
  () => pick(['10:00', '10:00:00', '10:00:00.123', '10:00:00,5Z', 'T10:00:00+03:00', ' 10:00:00-0300']),
  () => pick(['level', 'severity', 'Level', 'msg', 'message', 'a.b-c', 'status']) + pick(['=', '=', ':', ' = ']) + pick(['', '"']) + pick(words) + pick(['', '"', '\\"']),
  () => JSON.stringify({ [pick(['level', 'severity', 'LEVEL', 'msg', '7', 'x'])]: pick([...words, 5, null]), [pick(['level', 'message', 'y'])]: pick(words) }) + pick(['', '', ' x']),
  () => pick([' ', ' ', '  ', '\t', '\u00a0', '\ufeff', '\u2028', '\u0085', '\r', '\n']),
  () => pick(['|', '|', '||', '[', ']', '-', ' - ', ':', ': ', '.', ',', '"', '{', '}', '\\', '→', '✅ ', '\u{1F600}', '_', '=', '(']),
  () => pick(['0', '00', '3', '0.5', 'main', 'app.db', 'at ', '    at ', 'Caused by:', '... ', 'java.io.IOException', 'x', 'é', '漢', 'ß'])
]
const line = () => Array.from({ length: 1 + next(9) }, () => pick(pieces)()).join(pick(['', ' ', ' ']))
let failures = 0
const check = (name, wanted, got, input) => {
  if (!isDeepStrictEqual(wanted ?? null, got ?? null) && ++failures <= 8) console.log(name, JSON.stringify(input), JSON.stringify(wanted), JSON.stringify(got))
}
for (let i = 0; i < count; i++) {
  const text = line()
  check('level', original.level(text), port.level(text), text)
  check('timestamp', original.timestamp(text), port.timestamp(text), text)
  if (i % 20 === 0) {
    const document = Array.from({ length: next(20) }, () => pick(['', '    at x', line(), line()])).join(pick(['\n', '\r\n']))
    check('analyze', await original.analyze(document), await port.analyze(document), document)
    const [levels, query] = [[next(12), next(12)].slice(next(3)), pick(['', 'error', 'É', 'at'])]
    check('filter', await original.filter(document, levels, query), await port.filter(document, levels, query), [document, levels, query])
  }
}
console.log(`${count} lines, seed ${start}: ${failures} differences`)
process.exitCode = failures ? 1 : 0
