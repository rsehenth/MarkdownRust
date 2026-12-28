// What a release needs, for tests: a key that lives only in memory, manifests and a server on this computer that
// answers as GitHub does. `node updatekit.mjs` writes again the signed examples of fixtures/updates.
import { createHash, generateKeyPairSync, sign } from 'node:crypto'
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ROOT } from './paths.mjs'

export function newKey() {
  const { privateKey, publicKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' })
  return {
    spki: publicKey.export({ type: 'spki', format: 'der' }).toString('base64'),
    sign: (bytes) => sign('sha256', bytes, { key: privateKey, dsaEncoding: 'ieee-p1363' }),
  }
}

export const fileName = (version, kind) => `markdown-rust-win-x64-${version}-${kind === 'nsis' ? 'setup' : 'portable'}.exe`

export function manifest(version, files, change = {}) {
  const artifacts = Object.entries(files).map(([kind, bytes]) => ({
    platform: 'win32', arch: 'x64', kind, name: fileName(version, kind), size: bytes.length,
    sha256: createHash('sha256').update(bytes).digest('hex'),
  }))
  return { schema: 1, product: 'com.markdownrust.app', repository: 'rsehenth/MarkdownRust', channel: 'stable',
    version, tag: `v${version}`, notes: 'Notes of an invented release.\n\nSecond line, with acentuação.', artifacts, ...change }
}

/** `files` by kind. `list(row)` gives the releases of the server from the good one. `stall` sends the start of a large
 * file and then nothing. `change(assets)` may damage what is served, by name, after it was signed. */
export async function serve({ version = '9.1.0', files = {}, key = newKey(), trusted = key, wait = 1, change = () => {}, status = 200, releases, list = (row) => [row], slow = 0, stall = false }) {
  const bytes = Buffer.from(JSON.stringify(manifest(version, files)))
  const assets = { 'markdown-rust-update.json': bytes, 'markdown-rust-update.json.sig': key.sign(bytes) }
  for (const [kind, data] of Object.entries(files)) assets[fileName(version, kind)] = data
  const sizes = Object.fromEntries(Object.entries(assets).map(([name, data]) => [name, data.length]))
  change(assets)
  const asked = []
  const server = http.createServer(async (request, response) => {
    asked.push({ address: request.url, cookies: request.headers.cookie, agent: request.headers['user-agent'] })
    const place = `http://127.0.0.1:${server.address().port}`
    if (request.url.startsWith('/api')) {
      if (status !== 200) return response.writeHead(status).end()
      const row = { tag_name: `v${version}`, draft: false, prerelease: false, published_at: '2026-01-01T00:00:00Z',
        assets: Object.entries(sizes).map(([name, size]) => ({ name, size, state: 'uploaded', browser_download_url: `${place}/files/v${version}/${name}` })) }
      return response.end(JSON.stringify(releases ?? list(row)))
    }
    const name = path.posix.basename(request.url)
    if (!(name in assets)) return response.writeHead(404).end()
    if (request.url.startsWith('/files/')) return response.writeHead(302, { location: assets.location ?? `${place}/stored/${name}` }).end()
    const data = assets[name]
    response.writeHead(200, { 'content-length': data.length })
    if (stall && data.length > 1e5) return response.write(data.subarray(0, data.length / 4))
    if (!slow || data.length < 1e5) return response.end(data)
    for (let at = 0; at < data.length && !response.destroyed; at += data.length / 20) {
      response.write(data.subarray(at, at + data.length / 20))
      await new Promise((resolve) => setTimeout(resolve, slow))
    }
    response.end()
  })
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
  const place = `http://127.0.0.1:${server.address().port}`
  const channel = { api: `${place}/api`, assets: `${place}/files/`, redirect: `${place}/stored/`, key: trusted.spki, wait }
  return { channel, asked, close: () => { server.closeAllConnections(); server.close() } }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const key = newKey()
  const files = { nsis: Buffer.from('setup'), portable: Buffer.from('portable') }
  const folder = path.join(ROOT, 'fixtures/updates')
  const good = manifest('9.1.0', files)
  const [setup, portable] = good.artifacts
  const with_ = (change) => JSON.stringify({ ...good, ...change })
  const file = (change) => with_({ artifacts: [{ ...setup, ...change }] })
  const wrong = {
    'the product of Markdown Core': with_({ product: 'com.markdowncore.app' }),
    'the repository of Markdown Core': with_({ repository: 'rsehenth/markdown-core' }),
    'another schema': with_({ schema: 2 }),
    'another channel': with_({ channel: 'beta' }),
    'another version': with_({ version: '9.1.1' }),
    'another tag': with_({ tag: 'v9.1.1' }),
    'an unknown property': with_({ later: 1 }),
    'a repeated property': JSON.stringify(good).replace('{"schema":1,', '{"schema":1,"schema":1,'),
    'spaces': JSON.stringify(good, null, 1),
    'no files': with_({ artifacts: [] }),
    'the same file twice': with_({ artifacts: [setup, setup] }),
    'a file of Markdown Core': file({ name: 'markdown-core-win-x64-9.1.0-setup.exe' }),
    'a file in another folder': file({ name: `..\\${setup.name}` }),
    'the name of another kind': file({ name: portable.name }),
    'another processor': file({ arch: 'arm64' }),
    'an empty file': file({ size: 0 }),
    'a file too large': file({ size: 512 * 1024 * 1024 + 1 }),
    'a short hash': file({ sha256: setup.sha256.slice(1) }),
    'a hash in capitals': file({ sha256: setup.sha256.toUpperCase() }),
    'notes too long': with_({ notes: 'x'.repeat(12_001) }),
  }
  fs.mkdirSync(folder, { recursive: true })
  fs.writeFileSync(path.join(folder, 'key.txt'), key.spki)
  fs.writeFileSync(path.join(folder, 'manifest.json'), JSON.stringify(good))
  fs.writeFileSync(path.join(folder, 'manifest.sig'), key.sign(Buffer.from(JSON.stringify(good))))
  fs.writeFileSync(path.join(folder, 'wrong.json'), JSON.stringify(Object.entries(wrong).map(([name, text]) => [name, text, key.sign(Buffer.from(text)).toString('base64')])))
}
