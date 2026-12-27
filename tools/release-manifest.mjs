// Creates and verifies release manifests without opening a private key.
import assert from 'node:assert/strict'
import { createHash, createPublicKey, verify } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

const MANIFEST = 'markdown-rust-update.json'
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')

function canonical(folder, version, notes) {
  assert.match(version, /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/)
  assert.ok(Buffer.byteLength(notes) <= 12_000, 'Release notes exceed updater limit')
  const artifacts = [['nsis', 'setup'], ['portable', 'portable']].map(([kind, suffix]) => {
    const name = `markdown-rust-win-x64-${version}-${suffix}.exe`
    const bytes = fs.readFileSync(path.join(folder, name))
    assert.ok(bytes.length > 0 && bytes.length <= 512 * 1024 * 1024, 'Invalid asset size')
    return { platform: 'win32', arch: 'x64', kind, name, size: bytes.length, sha256: hash(bytes) }
  })
  return Buffer.from(JSON.stringify({
    schema: 1, product: 'com.markdownrust.app', repository: 'rsehenth/MarkdownRust',
    channel: 'stable', version, tag: `v${version}`, notes, artifacts,
  }))
}

function p1363(der) {
  assert.ok(der[0] === 0x30 && der[1] === der.length - 2 && der.length <= 72, 'Invalid ECDSA sequence')
  let at = 2
  const numbers = []
  for (let n = 0; n < 2; n++) {
    assert.equal(der[at++], 2, 'Expected an integer')
    const size = der[at++]
    assert.ok(size >= 1 && size <= 33 && at + size <= der.length, 'Invalid integer length')
    let number = der.subarray(at, at + size)
    at += size
    assert.ok((number[0] & 128) === 0, 'Expected a positive integer')
    if (number.length > 1 && number[0] === 0) {
      assert.ok(number[1] & 128, 'Unnecessary padding')
      number = number.subarray(1)
    }
    assert.ok(number.length <= 32, 'Integer does not fit P-256')
    numbers.push(Buffer.concat([Buffer.alloc(32 - number.length), number]))
  }
  assert.equal(at, der.length, 'Trailing signature bytes')
  return Buffer.concat(numbers)
}

const [mode, folder, version, arg, fingerprint] = process.argv.slice(2)
if (mode === 'prepare') {
  const bytes = canonical(folder, version, fs.readFileSync(arg, 'utf8'))
  fs.writeFileSync(path.join(folder, MANIFEST), bytes, { flag: 'wx' })
  console.log(`${hash(bytes)}  ${MANIFEST}`)
} else if (mode === 'convert-signature') {
  fs.writeFileSync(version, p1363(fs.readFileSync(folder)), { flag: 'wx' })
} else if (mode === 'verify') {
  const bytes = fs.readFileSync(path.join(folder, MANIFEST))
  const { notes } = JSON.parse(bytes)
  assert.deepEqual(bytes, canonical(folder, version, notes), 'Manifest or package bytes differ')
  const sig = fs.readFileSync(path.join(folder, MANIFEST + '.sig'))
  assert.equal(sig.length, 64)
  const spki = Buffer.from(fs.readFileSync(arg, 'utf8').trim(), 'base64')
  assert.equal(hash(spki), fingerprint, 'Unexpected public key fingerprint')
  const key = createPublicKey({ key: spki, format: 'der', type: 'spki' })
  assert.equal(key.asymmetricKeyDetails?.namedCurve, 'prime256v1')
  assert.ok(verify('sha256', bytes, { key, dsaEncoding: 'ieee-p1363' }, sig), 'Invalid signature')
  console.log('Signature, canonical manifest and both artifact hashes verified.')
} else {
  console.error('Usage: release-manifest.mjs prepare <folder> <version> <notes> | convert-signature <der> <sig> | verify <folder> <version> <public-spki.txt> <fingerprint>')
  process.exitCode = 1
}
