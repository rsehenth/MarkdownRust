// node make-inputs.mjs <log-analysis.spec.ts> > inputs.jsonl: fictitious lines only.
// Takes the string literals of the component's own tests and adds cases around JavaScript details.
import fs from 'node:fs'

const spec = fs.readFileSync(process.argv[2], 'utf8')
const literals = [...spec.matchAll(/'((?:[^'\\\n]|\\.)*)'/g)].map((m) => Function(`return '${m[1]}'`)())
  .filter((text) => text.length > 3 && !text.startsWith('@/'))
const hard = [
  // Offsets are UTF-16 units: an emoji counts two.
  '2026-03-01 10:00:00 | \u{1F600} | ERROR | x', '{"msg":"\u{1F600}","level":"error"}', '\u{1F600} ERROR x', 'level=error msg="\u{1F600}" a=1',
  // White space as JavaScript defines it.
  '\ufeffERROR x', '\ufeff2026-03-01 10:00:00 ERROR x', '\u0085ERROR x', '\u00a0ERROR: x', '2026-03-01\u00a010:00:00 WARN x', '\u2028ERROR x', 'ERROR\u0085x',
  // Object keys: integers first, last duplicate wins, escapes, surrogates, big numbers.
  '{"severity":"warn","level":"error"}', '{"level":"info","1":"x","level":"error"}', '{"level":"err\\u006fr","message":"x"}', '{"le\\u0076el":"error"}',
  '{"level":"\\ud800"}', '{"level":1e999,"severity":"fatal"}', '{"level":"error"', '{"level":"error"} x', '{"__proto__":"error","level":"info"}',
  '2026-03-01T10:00:00Z {"level":"PANIC","msg":"x"}', '{"a":{"level":"error"}}', '{"msg":"level"}', '{ "Level" : "Emergency" }', '{"level":"","severity":"alert"}',
  '{"level":error}', '{"level":"error" x}', '{"\\ud800":1,"level":"error"}', '{"level":"error",}', '{}', '{"level":"err\u0001or"}',
  // Case folding with the "iu" and "i" flags: the Kelvin sign and the long s.
  'S\u212aIP: x', 's\u017fuccess: x', 'pa\u017fs: x', 'level=\u017fuccess a=1', 'ATEN\u00c7\u00c3O: x', 'aten\u00e7\u00e3o: x', 'ATENC\u0327A\u0303O: x', 'cr\u00edtico: x',
  // Words, limits and pairs.
  'ERROR_1 x', 'ERROR1 x', 'ERROR\u00e9 x', 'ERROR\u0661 x', '10:00:00 a=1 level="error" b="x \\" y"', 'level= severity=error a=1', 'level="" a=1', 'a=1 level=error"', '\tlevel=error\ta=1',
  '2026-03-01 10:00:00 - a.b$/c - ERROR - x', `[${'a'.repeat(60)}] ERROR x`, `2026-03-01 [${'a'.repeat(61)}] ERROR x`, `2026-03-01 ${'a'.repeat(61)} | ERROR | x`,
  'Failed: 0', 'FAILED = 00', 'FAILED = 0.5', 'FAILED: 0,', 'Mar  1 10:00:00 x', 'Mar 01 10:00:00.5+0300 ERROR x', '99/99/9999 99:99 ERROR x', '٢٠٢٦-٠٣-٠١ ERROR x',
  '10:00:00 | a | b | ERROR | x', '10:00:00 | a | b | c | ERROR | x', '| a | ERROR | x',
  '', ' ', '|', '||', '| |', '| ERROR |', '|ERROR|', '|ERROR| ', '|\ufeffERROR\ufeff| x', '[ERROR x', 'ERROR] x', '[ERROR]: x', 'ERROR\rWARN x', 'x\nERROR y'
]
const words = 'ERROR error WARN Warning INFO DEBUG FATAL OK ok ERRO falhou'.split(' ')
const before = ['', '  ', '2026-03-01 ', '10:00 ', '[2026-03-01T10:00:00Z] ', '2026-03-01 10:00:00 [main] ', 'x ']
const after = ['', ' x', ': x', ': 0', ' | x', '=1', '. x', ']']
const grid = before.flatMap((a) => words.flatMap((w) => after.map((b) => a + w + b)))
let seed = 7
const next = (n) => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) % n
const lines = [...new Set([...literals, ...hard])]
const documents = Array.from({ length: 150 }, () => Array.from({ length: 1 + next(14) }, () => {
  const kind = next(10)
  return kind < 2 ? '' : kind < 4 ? '    at com.example.App.run(App.java:10)' : lines[next(lines.length)]
}).join(['\n', '\r\n', '\r'][next(3)]))
documents.push('', '\n', '\n\n', 'a\r\r\nb', ...documents.slice(0, 10).map((text) => text + '\n'))
const out = (fn, ...args) => console.log(JSON.stringify({ fn, args }))
for (const line of [...lines, ...grid]) { out('level', line); out('timestamp', line) }
for (const text of documents) {
  out('analyze', text)
  out('filter', text, [], ['', 'ERROR', '\u0130', 'at '][next(4)])
  out('filter', text, [1 + next(10), 1 + next(10)], ['', 'x'][next(2)])
}
