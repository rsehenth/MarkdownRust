// node buttons.mjs [case...]: the gear and the A of the top bar, by mouse messages of Windows and by keyboard, in the
// states where they used to do nothing and in the usual ones. Also that open windows keep the keys to themselves.
import fs from 'node:fs'
import path from 'node:path'
import { drive, runCases, sleep } from './launch.mjs'

const LIGHT = { language: 'en', follow_system: false, dark: false }
// From the right edge of the window, whatever its width.
const [GEAR, A] = [153, 121]

/** Presses real buttons, then reads the state the next key finds. */
const toggles = ({ keys = '', files = [], settings = {}, size = [1280, 840] }) => async (folder, same) => {
  const profile = path.join(folder, 'profile')
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ ...LIGHT, ...settings }))
  fs.writeFileSync(path.join(profile, 'session.json'), JSON.stringify({ bounds: [40, 40, ...size] }))
  const paths = files.map(([name, text]) => { const file = path.join(folder, name); fs.writeFileSync(file, text); return file })
  const click = async (app, right) => { await app.ask(`click ${size[0] - right} 17`, 'click'); await sleep(700) }
  const picture = (app, name) => app.ask(`picture ${path.join(folder, `${name}.bmp`)}`, 'picture')
  const press = (right) => (_, app) => click(app, right)
  const { app, state } = await drive(profile, { files: paths, keys: `${keys} wait:a wait:opened wait:closed wait:gear escape wait:escaped ctrl-alt-a wait:keys ctrl-alt-a ctrl-,`, steps: {
    a: press(A),
    opened: async ({ panel }, app) => { same('A opens', panel, true); await picture(app, 'panel'); await click(app, A) },
    closed: async ({ panel }, app) => { same('A closes', panel, false); await click(app, GEAR) },
    gear: async ({ modal }, app) => { same('gear', modal, 'preferences'); await picture(app, 'preferences') },
    escaped: ({ modal }) => same('Escape', modal, null),
    keys: ({ panel }) => same('Ctrl+Alt+A', panel, true),
  } })
  same('Ctrl+Alt+A and Ctrl+,', [state.panel, state.modal], [false, 'preferences'])
  same('texts', state.tabs.map((tab) => [tab.text, tab.dirty]), files.map(([, text]) => [text, false]))
  await app.ask('kill', 'killed')
}
const note = [['note.md', '# Title\n\nHello world\n']]

const editing = (keys, check) => async (folder, same) => {
  const file = path.join(folder, 'note.md')
  fs.writeFileSync(file, 'Hello world\n')
  const profile = path.join(folder, 'profile')
  fs.mkdirSync(profile)
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify(LIGHT))
  const { app, state } = await drive(profile, { files: [file], keys })
  await check(state, same)
  await app.ask('kill', 'killed')
}
const text = (expected) => (state, same) => same('text', state.tabs[0].text, expected)

await runCases('buttons', {
  empty: toggles({}),
  'empty-dark': toggles({ settings: { dark: true } }),
  'empty-narrow': toggles({ size: [640, 720] }),
  document: toggles({ files: note }),
  'document-dark': toggles({ files: note, settings: { dark: true } }),
  'document-narrow': toggles({ files: note, size: [640, 720] }),
  'document-smallest': toggles({ files: note, size: [480, 480] }),
  'search-hidden': toggles({ files: note, settings: { side: 'Search' }, keys: 'ctrl-shift-f type:x ctrl-j' }),
  'find-closed': toggles({ files: note, keys: 'ctrl-f type:x escape' }),
  log: toggles({ files: [['x.log', '2026-01-01 INFO a\n']] }),
  // Typing, the panel, Preferences and back: one history.
  history: editing('type:abc ctrl-alt-a ctrl-, click:300,192 escape click:1139,17 click:300,192 escape ctrl-z', text('Hello world\n')),
  'format-after-gear': editing('right click:1127,17 escape click:1159,17 click:1050,153', text('**Hello** world\n')),
  // Open windows keep the keys.
  preferences: editing('ctrl-, type:zzz ctrl-b ctrl-t ctrl-w backspace tab tab enter type:zzz escape type:x', text('xHello world\n')),
  bookmarks: editing('ctrl-shift-b type:zzz ctrl-b delete escape type:x', text('xHello world\n')),
  about: editing('ctrl-shift-p type:about enter type:zzz ctrl-w escape type:x', text('xHello world\n')),
  'one-to-another': editing('ctrl-, ctrl-shift-p type:bookmarks enter', (state, same) => same('window', state.modal, 'bookmarks')),
})
