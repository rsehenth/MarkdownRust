// node guide.mjs [case...]: the Welcome Board and the news of a version, in the real window on the private desktop.
// The profiles are new folders in results/guide. The update starts from a profile made by the real 0.5.0, a copy of
// the executable of stage 5 in results/old.
import fs from 'node:fs'
import path from 'node:path'
import { drive, runCases } from './launch.mjs'
import { RESULTS, ROOT, RUST_EXE } from './paths.mjs'

const guide = ['--guide']
const version = /^version = "(.+)"/m.exec(fs.readFileSync(path.join(ROOT, 'Cargo.toml'), 'utf8'))[1]
const json = (...parts) => JSON.parse(fs.readFileSync(path.join(...parts), 'utf8'))
const kill = (app) => app.ask('kill', 'killed')
// Every key that would change a document, its tabs or the window if it reached them.
const MEDDLE = 'type:zzz ctrl-b ctrl-s ctrl-w ctrl-t ctrl-a backspace delete ctrl-e ctrl-, ctrl-shift-p ctrl-alt-a pagedown'
const document = (folder, name = 'note.md', text = '# Mine\n\nBytes çã that stay\r\n') => {
  const file = path.join(folder, name)
  fs.writeFileSync(file, text)
  return { file, text }
}

await runCases('guide', {
  async first(folder, same) {
    const profile = path.join(folder, 'profile')
    let { app, state } = await drive(profile, { flags: guide })
    same('first start', state.modal, 'welcome')
    await kill(app)
    ;({ app, state } = await drive(profile, { flags: guide }))
    same('ended by force before the end', state.modal, 'welcome')
    same('closed', (await app.ask('close', 'closed')).clean, true)
    // The normal exit wrote settings and session: the profile is still new.
    ;({ app, state } = await drive(profile, { flags: guide, keys: 'enter' }))
    same('Enter starts', [state.modal, state.tabs.length], [null, 0])
    same('recorded', json(profile, 'guide.json').version, version)
    await app.ask('close', 'closed')
    ;({ app, state } = await drive(profile, { flags: guide }))
    same('normal start', state.modal, null)
    await kill(app)
  },
  async skip(folder, same) {
    const profile = path.join(folder, 'profile')
    fs.mkdirSync(profile)
    fs.writeFileSync(path.join(profile, 'guide.json'), '{}')
    fs.writeFileSync(path.join(profile, 'settings.json'), '{"language":"en"}')
    let { app, state } = await drive(profile, { flags: guide, keys: 'click:1230,700 wait:outside escape', steps: { outside: ({ modal }) => same('a click outside', modal, 'welcome') } })
    same('Escape', state.modal, null)
    await app.ask('close', 'closed')
    ;({ app, state } = await drive(profile, { flags: guide, keys: 'wait:start ctrl-shift-p type:welcome space type:guide enter', steps: { start: ({ modal }) => same('next start', modal, null) } }))
    same('again from the command', state.modal, 'welcome')
    await kill(app)
  },
  async document(folder, same) {
    const { file, text } = document(folder)
    const { app, state } = await drive(path.join(folder, 'profile'), { files: [file], flags: guide, keys: `wait:open ${MEDDLE}`, steps: { open: ({ modal, tabs }) => same('opened behind', [modal, tabs.length], ['welcome', 1]) } })
    same('nothing passed', [state.modal, state.tabs.length, state.tabs[0].text, state.tabs[0].dirty, state.tabs[0].mode, state.panel], ['welcome', 1, text.replaceAll('\r\n', '\n'), false, 'Editing', false])
    same('bytes', fs.readFileSync(file, 'utf8'), text)
    await kill(app)
  },
  // By keyboard, from the main button: languages, looks, presets, automatic saving.
  async settings(folder, same) {
    const profile = path.join(folder, 'profile')
    const { app, state } = await drive(profile, { flags: guide, keys: 'tab tab enter tab tab tab enter tab tab tab enter tab tab tab enter' })
    same('still open', state.modal, 'welcome')
    const saved = json(profile, 'settings.json')
    same('saved', [saved.language, saved.follow_system, saved.dark, saved.typography.size, saved.auto_save], ['pt', false, true, 14, true])
    await kill(app)
  },
  async mouse(folder, same) {
    const profile = path.join(folder, 'profile')
    fs.mkdirSync(profile)
    fs.writeFileSync(path.join(profile, 'guide.json'), '{}')
    fs.writeFileSync(path.join(profile, 'settings.json'), '{"language":"en","follow_system":false}')
    const { app, state } = await drive(profile, { flags: guide, keys: 'click:430,214 wait:es click:434,300 click:640,456 click:265,515', steps: { es: ({ modal }) => same('open', modal, 'welcome') } })
    const saved = json(profile, 'settings.json')
    same('saved', [saved.language, saved.dark, saved.auto_save], ['es', true, true])
    same('More in Preferences', [state.modal, json(profile, 'guide.json').version], ['preferences', version])
    await kill(app)
  },
  // A setting changed just before leaving is not lost.
  async quit(folder, same) {
    const profile = path.join(folder, 'profile')
    fs.mkdirSync(profile)
    fs.writeFileSync(path.join(profile, 'guide.json'), '{}')
    fs.writeFileSync(path.join(profile, 'settings.json'), '{"language":"en"}')
    await drive(profile, { flags: guide, keys: 'click:430,214 ctrl-q' }).then(({ app }) => kill(app), () => {})
    same('language', json(profile, 'settings.json').language, 'es')
  },
  async demo(folder, same) {
    const { file, text } = document(folder)
    const { app, state } = await drive(path.join(folder, 'profile'), { files: [file], flags: guide, keys: 'shift-tab enter' })
    same('demo', [state.modal, state.tabs.length, state.tabs[1]?.text.length > 200], [null, 2, true])
    same('a new document', state.tabs[1]?.name.includes('note'), false)
    same('bytes', fs.readFileSync(file, 'utf8'), text)
    await kill(app)
  },
  async update(folder, same) {
    const profile = path.join(folder, 'profile')
    const { file, text } = document(folder)
    const old = await drive(profile, { exe: path.join(RESULTS, 'old/MarkdownRust-0.5.0.exe'), files: [file], keys: 'ctrl-alt-a ctrl-alt-w' })
    await old.app.ask('close', 'closed')
    const before = json(profile, 'settings.json')
    same('made by 0.5.0', [before.panel, before.layout, fs.existsSync(path.join(profile, 'guide.json'))], [true, 'Wide', false])
    let { app, state } = await drive(profile, { flags: guide, keys: MEDDLE })
    same('news over the last session', [state.modal, state.tabs.map((tab) => [tab.name, tab.dirty])], ['news', [['note.md', false]]])
    await kill(app)
    ;({ app, state } = await drive(profile, { flags: guide }))
    same('ended by force before the end', state.modal, 'news')
    await kill(app)
    ;({ app, state } = await drive(profile, { flags: guide, keys: 'enter' }))
    same('Continue', state.modal, null)
    await app.ask('close', 'closed')
    ;({ app, state } = await drive(profile, { flags: guide }))
    same('once', [state.modal, state.tabs.length], [null, 1])
    await app.ask('close', 'closed')
    const after = json(profile, 'settings.json')
    same('settings', Object.keys(before).filter((key) => JSON.stringify(before[key]) !== JSON.stringify(after[key])), [])
    same('bytes', fs.readFileSync(file, 'utf8'), text)
  },
  // Simulated: there is no installer yet, so the file it will leave is written here.
  async reinstall(folder, same) {
    const [profile, exe, marker] = ['profile', 'MarkdownRust.exe', 'markdown-rust-installed'].map((name) => path.join(folder, name))
    fs.copyFileSync(RUST_EXE, exe)
    fs.writeFileSync(marker, 'first')
    let { app, state } = await drive(profile, { exe, flags: guide, keys: 'enter' })
    same('first', state.modal, null)
    await app.ask('close', 'closed')
    fs.writeFileSync(marker, 'second')
    ;({ app, state } = await drive(profile, { exe, flags: guide }))
    same('installed again', [state.modal, state.message.includes(version)], [null, true])
    await app.ask('close', 'closed')
    ;({ app, state } = await drive(profile, { exe, flags: guide }))
    same('then normal', [state.modal, state.message, json(profile, 'guide.json').install], [null, '', 'second'])
    await kill(app)
  },
  async 'second-window'(folder, same) {
    const profile = path.join(folder, 'profile')
    const { app } = await drive(profile, { flags: guide })
    // The report of the second has the same name, so the first must have ended its own.
    const other = await drive(profile, { flags: guide })
    same('only the first window', other.state.modal, null)
    await kill(other.app)
    await kill(app)
  },
  async damaged(folder, same) {
    const profile = path.join(folder, 'profile')
    fs.mkdirSync(profile)
    fs.writeFileSync(path.join(profile, 'guide.json'), 'not json')
    fs.writeFileSync(path.join(profile, 'settings.json'), '{"language":"es"}')
    const { app, state } = await drive(profile, { flags: guide, keys: 'escape' })
    same('news, then whole again', [state.modal, json(profile, 'guide.json').version], [null, version])
    await kill(app)
  },
})
