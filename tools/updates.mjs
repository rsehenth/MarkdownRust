// node updates.mjs [case...]: checking, downloading and handing over a new version, in the real window on the private
// desktop, against a server on this computer with a key made for each run. Nothing here reaches GitHub or uses a real
// release: the versions are invented and the "installer" is a copy of the probe that only leaves a mark.
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { drive, runCases } from './launch.mjs'
import { PROBE, ROOT, RUST_EXE } from './paths.mjs'
import { fileName, newKey, serve } from './updatekit.mjs'

const portable = Buffer.alloc(2_000_000, 'an invented program ')
const setup = fs.readFileSync(PROBE)
const files = { nsis: setup, portable }
const currentVersion = /^version = "(.+)"/m.exec(fs.readFileSync(path.join(ROOT, 'Cargo.toml'), 'utf8'))[1]
// Updates is followed by Shortcuts and File associations before the page buttons.
// Disabled buttons are not steps, and leaving the page takes the question back.
const PAGE = 'ctrl-, click:300,362'
const press = (button) => `click:300,362 ${'tab '.repeat(2 + button)}enter`
const CHECK = `${PAGE} ${press(1)}`
const NEXT = press(2)
const kill = (app) => app.ask('kill', 'killed')

/** A server and a profile that knows it. */
async function scene(folder, options = {}, settings = {}) {
  const server = await serve({ files, ...options })
  const [profile, channel] = [path.join(folder, 'profile'), path.join(folder, 'channel.json')]
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(channel, JSON.stringify(server.channel))
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ language: 'en', follow_system: false, ...settings }))
  const run = (keys, more = {}) => drive(profile, { keys, ...more, flags: ['--channel', channel, ...(more.flags ?? [])] })
  return { server, profile, run, left: () => fs.existsSync(path.join(profile, 'updates')) ? fs.readdirSync(path.join(profile, 'updates')) : [] }
}

/** A copy of the program with the mark that an installer will leave: simulated, there is none yet. */
function installed(folder) {
  const exe = path.join(folder, 'MarkdownRust.exe')
  fs.copyFileSync(RUST_EXE, exe)
  fs.writeFileSync(path.join(folder, 'markdown-rust-installed'), 'test')
  return exe
}

const refused = (options, phase) => async (folder, same) => {
  const { server, run, left } = await scene(folder, options)
  const { app, state } = await run(`${CHECK} until:${phase}`)
  same('no offer', [state.updates.version, state.updates.file, left()], [null, null, []])
  same('nothing but the list and its files', server.asked.some(({ address }) => /exe/.test(address)), false)
  await kill(app)
  server.close()
}
const spoiled = (change) => async (folder, same) => {
  const { server, run, left } = await scene(folder, { change })
  const { app, state } = await run(`${CHECK} until:Available ${NEXT} until:Failed(Integrity)`)
  same('nothing kept', [state.updates.file, left()], [null, []])
  await kill(app)
  server.close()
}
const name = fileName('9.1.0', 'portable')

await runCases('updates', {
  async portable(folder, same) {
    const { server, run, left } = await scene(folder)
    const { app, state } = await run(`${CHECK} until:Available wait:found ${NEXT} until:Ready ${NEXT}`, { steps: { found: async ({ updates }, app) => {
      await app.ask(`picture ${path.join(folder, 'found.bmp')}`, 'picture')
      same('found', updates.version, '9.1.0')
      same('not downloaded on its own', [left(), server.asked.some(({ address }) => address.endsWith('.exe'))], [[], false])
    } } })
    same('shown', [state.updates.phase, state.message], ['Ready', state.updates.file])
    same('bytes', createHash('sha256').update(fs.readFileSync(state.updates.file)).digest('hex'), createHash('sha256').update(portable).digest('hex'))
    same('asked without cookies', server.asked.filter(({ cookies }) => cookies).length, 0)
    same('named only as the program', [...new Set(server.asked.map(({ agent }) => agent))].length, 1)
    await kill(app)
    server.close()
  },
  current: refused({ version: currentVersion }, 'Current'),
  older: refused({ version: '0.5.0' }, 'Current'),
  'no-release': refused({ releases: [] }, 'NoRelease'),
  // What the policy leaves out: a pre-release, a draft and a version with a suffix, however new.
  'only-previews': refused({ list: (row) => [{ ...row, prerelease: true }, { ...row, draft: true }, { ...row, tag_name: 'v9.1.0-rc.1' }] }, 'NoRelease'),
  'same-version-and-a-preview': refused({ list: (row) => [{ ...row, prerelease: true }, { ...row, tag_name: `v${currentVersion}`, assets: [] }] }, 'Current'),
  async 'stable-below-previews'(folder, same) {
    const { server, run } = await scene(folder, { list: (row) => [{ ...row, tag_name: 'v9.9.0', prerelease: true }, { ...row, tag_name: 'v9.8.0', draft: true }, { ...row, tag_name: 'v9.7.0-beta.1' }, row] })
    const { app, state } = await run(`${CHECK} until:Available`)
    same('the stable one', state.updates.version, '9.1.0')
    await kill(app)
    server.close()
  },
  'no-manifest': refused({ list: (row) => [{ ...row, assets: row.assets.slice(2) }] }, 'Failed(Release)'),
  'no-signature': refused({ list: (row) => [{ ...row, assets: row.assets.filter(({ name }) => !name.endsWith('.sig')) }] }, 'Failed(Release)'),
  'changed-signature': refused({ change: (assets) => { const bytes = Buffer.from(assets['markdown-rust-update.json.sig']); bytes[10] ^= 1; assets['markdown-rust-update.json.sig'] = bytes } }, 'Failed(Signature)'),
  'server-error': refused({ status: 500 }, 'Failed(Network)'),
  'another-key': refused({ trusted: newKey() }, 'Failed(Signature)'),
  'changed-manifest': refused({ change: (assets) => { const bytes = Buffer.from(assets['markdown-rust-update.json']); bytes[bytes.indexOf('9.1.0')] = 56; assets['markdown-rust-update.json'] = bytes } }, 'Failed(Signature)'),
  'another-place': refused({ change: (assets) => { assets.location = 'http://127.0.0.1:9/elsewhere' } }, 'Failed(Release)'),
  'no-file-for-this-kind': refused({ files: { nsis: setup } }, 'Failed(Incompatible)'),
  'changed-file': spoiled((assets) => { const bytes = Buffer.from(portable); bytes[1000] ^= 1; assets[name] = bytes }),
  'longer-file': spoiled((assets) => { assets[name] = Buffer.concat([portable, Buffer.from('more')]) }),
  'shorter-file': spoiled((assets) => { assets[name] = portable.subarray(0, 900_000) }),
  async 'no-network'(folder, same) {
    const { server, run } = await scene(folder)
    server.close()
    const { app, state } = await run(`${CHECK} until:Failed(Network)`)
    same('explained', state.updates.text.startsWith('GitHub could not be reached'), true)
    await kill(app)
  },
  async 'rate-limit'(folder, same) {
    const { server, run } = await scene(folder, { status: 403 })
    const { app } = await run(`${CHECK} until:Failed(RateLimit) ${press(1)} until:Failed(RateLimit) ${press(1)}`)
    same('asked once', server.asked.length, 1)
    await kill(app)
    server.close()
  },
  async cancel(folder, same) {
    const { server, run, left } = await scene(folder, { slow: 250 })
    // While downloading, Check is disabled and Cancel comes first.
    const { app } = await run(`${CHECK} until:Available ${NEXT} until:Downloading ${press(1)} until:Canceled wait:stopped ${NEXT} until:Ready`, { steps: { stopped: () => same('nothing kept', left(), []) } })
    same('again', left().length, 1)
    await kill(app)
    server.close()
  },
  // Nothing arrives any more: Cancel ends it when the wait for the next bytes does, after 15 seconds.
  async 'cancel-stalled'(folder, same) {
    const { server, run, left } = await scene(folder, { stall: true })
    const { app } = await run(`${CHECK} until:Available ${NEXT} until:Downloading ${press(1)} until:Canceled`)
    same('nothing kept', left(), [])
    await kill(app)
    server.close()
  },
  async 'dismissed-then-newer'(folder, same) {
    const { server, profile, run } = await scene(folder, { version: '9.2.0' }, { automatic_updates: true, update_dismissed: '9.1.0' })
    const { app, state } = await run('until:Available')
    same('a newer one is told', [state.updates.version, state.updates.notice], ['9.2.0', true])
    same('still the old answer', JSON.parse(fs.readFileSync(path.join(profile, 'settings.json'), 'utf8')).update_dismissed, '9.1.0')
    await kill(app)
    server.close()
  },
  // The switch follows Check on the page. It works at once, both ways.
  async 'automatic-switch'(folder, same) {
    const { server, profile, run } = await scene(folder, { wait: 6 }, { automatic_updates: true })
    const saved = () => JSON.parse(fs.readFileSync(path.join(profile, 'settings.json'), 'utf8')).automatic_updates
    const { app, state } = await run(`${PAGE} ${press(2)} wait:off ${Array.from({ length: 16 }, (_, index) => `wait:w${index}`).join(' ')} wait:quiet ${press(2)} until:Available`, { steps: {
      off: async () => { await new Promise((resolve) => setTimeout(resolve, 600)); same('off', saved(), false) },
      quiet: () => same('asked nothing', server.asked.length, 0),
    } })
    same('on again', [saved(), state.updates.version], [true, '9.1.0'])
    await kill(app)
    server.close()
  },
  async automatic(folder, same) {
    const { server, profile, run } = await scene(folder, {}, { automatic_updates: true })
    const file = path.join(folder, 'note.md')
    fs.writeFileSync(file, 'Text\n')
    // The notice waits for the guide, takes no focus and does not come back.
    fs.writeFileSync(path.join(profile, 'guide.json'), '{}')
    const first = await run('until:Available wait:guide escape wait:notice type:abc click:1139,755 wait:closed', { files: [file], flags: ['--guide'], steps: {
      guide: ({ modal, updates }) => same('under the guide', [modal, updates.notice], ['welcome', false]),
      notice: async ({ modal, updates }, app) => { same('after it', [modal, updates.notice], [null, true]); await app.ask(`picture ${path.join(folder, 'notice.bmp')}`, 'picture') },
      closed: ({ updates, tabs }) => same('dismissed', [updates.notice, tabs[0].text], [false, 'abcText\n']),
    } })
    same('nothing downloaded', server.asked.some(({ address }) => address.endsWith('.exe')), false)
    await kill(first.app)
    const settings = JSON.parse(fs.readFileSync(path.join(profile, 'settings.json'), 'utf8'))
    same('kept', [settings.update_dismissed, settings.updates_checked > 1e9], ['9.1.0', true])
    fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ ...settings, updates_checked: 5 }))
    const again = await run('until:Available', { files: [file] })
    same('not twice', again.state.updates.notice, false)
    await kill(again.app)
    const count = server.asked.length
    const today = await run('wait:a wait:b wait:c wait:d', { files: [file] })
    same('once a day', server.asked.length, count)
    await kill(today.app)
    server.close()
  },
  async off(folder, same) {
    const { server, run } = await scene(folder)
    const { app, state } = await run(`${PAGE} wait:a wait:b wait:c wait:d`)
    same('asked nothing', [server.asked.length, state.updates.phase], [0, 'Idle'])
    await kill(app)
    server.close()
  },
  async 'no-channel'(folder, same) {
    const { app, state } = await drive(path.join(folder, 'profile'), { keys: `${CHECK} ctrl-, click:300,362` })
    same('off', [state.modal, state.updates.phase, state.updates.version], ['preferences', 'Idle', null])
    await kill(app)
  },
  // The installer of these is a stand-in; the questions, the second check and the way out are the real ones.
  async 'install-simulated'(folder, same) {
    const exe = installed(folder)
    const { server, profile, run } = await scene(folder)
    const file = path.join(folder, 'note.md')
    fs.writeFileSync(file, 'Text\n')
    const ran = () => fs.globSync(path.join(profile, 'updates/*/*.ran').replaceAll('\\', '/')).length
    const INSTALL = `${NEXT} tab enter`
    const picture = path.join(folder, 'question.bmp')
    const { app } = await run(`type:New ${CHECK} until:Available ${NEXT} until:Ready ${NEXT} wait:confirm tab enter until:Installing wait:cancel until:Ready wait:kept ${INSTALL} until:Installing`, { exe, files: [file], steps: {
      confirm: (_, app) => app.ask(`picture ${path.join(folder, 'confirm.bmp')}`, 'picture'),
      cancel: async (_, app) => same('asked', (await app.ask(`answer 3 ${picture}`, 'answer')).done, true),
      kept: ({ tabs, updates }) => same('canceled', [ran(), tabs.length, tabs[0].dirty, updates.phase, fs.readFileSync(file, 'utf8')], [0, 1, true, 'Ready', 'Text\n']),
    } })
    same('asked again', (await app.ask('answer 1', 'answer')).done, true)
    for (let i = 0; i < 200 && !ran(); i++) await new Promise((resolve) => setTimeout(resolve, 50))
    same('saved, then started', [fs.readFileSync(file, 'utf8'), ran()], ['NewText\n', 1])
    same('the program left', (await app.ask('close', 'closed')).clean, true)
    server.close()
  },
  async 'install-without-saving'(folder, same) {
    const exe = installed(folder)
    const { server, profile, run } = await scene(folder)
    const file = path.join(folder, 'note.md')
    fs.writeFileSync(file, 'Text\n')
    const ran = () => fs.globSync(path.join(profile, 'updates/*/*.ran').replaceAll('\\', '/')).length
    const { app } = await run(`type:New ${CHECK} until:Available ${NEXT} until:Ready ${NEXT} tab enter until:Installing`, { exe, files: [file] })
    same('nothing starts before the answer', ran(), 0)
    same('asked', (await app.ask('answer 2', 'answer')).done, true)
    for (let i = 0; i < 200 && !ran(); i++) await new Promise((resolve) => setTimeout(resolve, 50))
    same('left as it was, then started', [fs.readFileSync(file, 'utf8'), ran()], ['Text\n', 1])
    same('the program left', (await app.ask('close', 'closed')).clean, true)
    server.close()
  },
  async 'install-changed-file'(folder, same) {
    const exe = installed(folder)
    const { server, profile, run } = await scene(folder)
    const { app, state } = await run(`${CHECK} until:Available ${NEXT} until:Ready wait:swap ${NEXT} tab enter until:Failed(Integrity)`, { exe, steps: {
      swap: ({ updates }) => { const bytes = Buffer.from(setup); bytes[5000] ^= 1; fs.writeFileSync(updates.file, bytes) },
    } })
    same('refused and removed', [state.updates.file, fs.readdirSync(path.join(profile, 'updates'))], [null, []])
    await kill(app)
    server.close()
  },
  async 'install-two-windows'(folder, same) {
    const exe = installed(folder)
    const { server, profile, run } = await scene(folder)
    let other
    const { app, state } = await run(`${CHECK} until:Available ${NEXT} until:Ready wait:other ${NEXT} tab enter`, { exe, steps: {
      // Its own report, so both can run.
      other: async () => { other = await drive(profile, { exe, report: 'other' }) },
    } })
    same('waits for the other window', [state.updates.phase, state.message.startsWith('Close the other windows')], ['Ready', true])
    await kill(other.app)
    await kill(app)
    server.close()
  },
})
