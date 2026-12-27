// Simulates setup's language file and installation marker in disposable copies.
import fs from 'node:fs'
import path from 'node:path'
import { drive, runCases } from './launch.mjs'
import { RUST_EXE } from './paths.mjs'

const languageFile = 'markdown-rust-language'
const marker = 'markdown-rust-installed'
const readSettings = (profile) => JSON.parse(fs.readFileSync(path.join(profile, 'settings.json'), 'utf8'))
const first = (code) => async (folder, same) => {
  const exe = path.join(folder, 'MarkdownRust.exe')
  const profile = path.join(folder, 'profile')
  fs.copyFileSync(RUST_EXE, exe)
  fs.writeFileSync(path.join(folder, languageFile), code)
  fs.writeFileSync(path.join(folder, marker), 'fresh')
  const { app, state } = await drive(profile, { exe, flags: ['--guide'] })
  same('Welcome Board', state.modal, 'welcome')
  same('interface language', state.language, code)
  same('saved before any welcome action', readSettings(profile).language, code)
  await app.ask('kill', 'killed')
}

await runCases('install-language', {
  'Brazilian Portuguese': first('pt'),
  'English': first('en'),
  'Spanish': first('es'),
  async reinstall(folder, same) {
    const exe = path.join(folder, 'MarkdownRust.exe')
    const profile = path.join(folder, 'profile')
    fs.copyFileSync(RUST_EXE, exe)
    fs.mkdirSync(profile)
    fs.writeFileSync(path.join(profile, 'settings.json'), '{"language":"es"}')
    fs.writeFileSync(path.join(folder, languageFile), 'pt')
    fs.writeFileSync(path.join(folder, marker), 'reinstall')
    const { app, state } = await drive(profile, { exe, flags: ['--guide'] })
    same('existing choice survives a different setup language', readSettings(profile).language, 'es')
    same('interface preserves the choice', state.language, 'es')
    await app.ask('kill', 'killed')
  },
})
