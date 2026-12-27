// node network.mjs: what the program asks from the network, against a server of our own on this computer.
// With the settings off nothing may be asked; on, only the pictures and the diagrams of the document.
import http from 'node:http'
import fs from 'node:fs'
import path from 'node:path'
import { inflateRawSync } from 'node:zlib'
import { rust, sleep } from './launch.mjs'
import { RESULTS } from './paths.mjs'

const base = path.join(RESULTS, 'network')
const asked = []
const drawing = (color) => `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="90"><rect width="320" height="90" rx="12" fill="${color}"/></svg>`
const server = http.createServer((request, response) => {
  asked.push({ address: request.url, cookies: request.headers.cookie })
  response.setHeader('set-cookie', 'a=1')
  response.end(drawing(request.url.startsWith('/plantuml') ? '#b45309' : '#0f766e'))
})
await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
const place = `http://127.0.0.1:${server.address().port}`
const source = 'Bob -> Alice : água'
const text = `# Network\n\n![remote](${place}/picture.svg)\n\n\`\`\`plantuml\n${source}\n\`\`\`\n\nEnd\n`

function decode(code) {
  const digits = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_'
  const bits = [...code].map((c) => digits.indexOf(c).toString(2).padStart(6, '0')).join('')
  return inflateRawSync(Buffer.from(bits.match(/.{8}/g).map((byte) => parseInt(byte, 2)))).toString()
}

let failed = 0
async function run(name, settings, expected) {
  asked.length = 0
  const folder = path.join(base, name)
  const profile = path.join(folder, 'profile')
  fs.rmSync(profile, { recursive: true, force: true })
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(folder, 'document.md'), text)
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ follow_system: false, language: 'en', outline: false, plantuml_server: `${place}/plantuml`, ...settings }))
  const report = path.join(profile, 'report.json')
  const app = rust('--profile', profile, path.join(folder, 'document.md'), '--drive', report, '--keys', 'ctrl-end')
  for (let i = 0; i < 400 && !fs.existsSync(report); i++) await sleep(50)
  await sleep(700)
  await app.ask(`picture ${path.join(base, `${name}.bmp`)}`, 'picture')
  await app.ask('kill', 'killed')
  const seen = asked.map(({ address }) => address.replace(/^\/plantuml\/svg\/(.*)$/, (_, code) => `diagram ${decode(code)}`)).sort()
  const good = JSON.stringify(seen) === JSON.stringify(expected) && asked.every(({ cookies }) => !cookies)
  failed += !good
  console.log(good ? 'ok' : 'FAILED', name, JSON.stringify(seen))
}
await run('off', {}, [])
await run('images', { remote_images: true }, ['/picture.svg'])
await run('plantuml', { plantuml_online: true }, [`diagram ${source}`])
await run('both', { remote_images: true, plantuml_online: true }, ['/picture.svg', `diagram ${source}`])
server.close()
process.exitCode = failed ? 1 : 0
