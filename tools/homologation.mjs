// node homologation.mjs [case...]: what the owner found while testing 0.5.1, with a mouse that really holds its button
// and with the keyboard, in the real window on the private desktop: views, panel, themes seen before they are chosen,
// menus of the side panel, scale of the interface and the guide that moves. Nothing is ever sent to the Recycle Bin.
import fs from 'node:fs'
import path from 'node:path'
import { drive, runCases, sleep } from './launch.mjs'

const TEXT = '# Title\n\nHello **world** and more text.\n\n## Part one\n\nText of one.\n\n### Inside\n\nDeep.\n\n## Part two\n\nText of two.\n'
const json = (...parts) => JSON.parse(fs.readFileSync(path.join(...parts), 'utf8'))
const near = (one, other, by = 3) => Math.abs(one - other) <= by

/** Opens a new profile and runs the steps one after another; each one gets the state the last one left. */
async function play(folder, { settings = {}, size = [1280, 840], files = ['note.md'], guide = false, before = '', profile = path.join(folder, 'profile'), fresh = true }, steps) {
  const docs = path.join(folder, 'docs')
  if (fresh) {
    fs.mkdirSync(profile)
    fs.mkdirSync(docs)
    for (const [name, text] of [['note.md', TEXT], ['other.md', '# Other\n'], ['x.log', '2026-01-01 INFO a\n'], ['last.md', '# Last\n']]) fs.writeFileSync(path.join(docs, name), text)
    fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ language: 'en', follow_system: false, sort_by_name: true, ...settings }))
    fs.writeFileSync(path.join(profile, 'session.json'), JSON.stringify({ bounds: [40, 40, ...size], folders: [docs], unfolded: [docs] }))
    if (guide) fs.writeFileSync(path.join(profile, 'guide.json'), '{}')
  }
  let from = null
  const names = steps.map((_, index) => `s${index}`)
  const run = steps.map((step) => async (state, app) => {
    from = app
    app.click = async (x, y, name = 'click') => { const answer = await app.ask(`${name} ${x} ${y}`, name); await sleep(450); return answer }
    app.shot = (name) => app.ask(`picture ${path.join(folder, `${name}.bmp`)}`, 'picture')
    await step(state, app, { profile, docs })
  })
  // A step may ask for keys before the next one.
  const keys = steps.map((step, index) => `wait:${names[index]} ${step.then ?? ''}`).join(' ')
  const { app, state } = await drive(profile, { files: files.map((name) => path.join(docs, name)), flags: guide ? ['--guide'] : [], keys: `${before} ${keys}`, steps: Object.fromEntries(names.map((name, index) => [name, run[index]])) })
  return { app: from ?? app, state, profile, docs }
}
/** A step followed by keys. */
const step = (then, act = () => {}) => Object.assign((...all) => act(...all), { then })
const kill = (app) => app.ask('kill', 'killed')

const [READING, EDITING, SOURCE, LOGS] = [830, 897, 961, 1040]
const [PALETTE, A] = [1103, 1159]
const mode = (state) => state.tabs[state.active].mode

const views = (size, places, a) => async (folder, same) => {
  const { app, state } = await play(folder, { size, before: 'ctrl-a type:abc shift-left shift-left' }, [
    (state, app) => { same('starts', [mode(state), state.tabs[0].text, state.tabs[0].selection], ['Editing', 'abc', { start: 1, end: 3 }]); return app.click(places[0], 17) },
    (state, app) => { same('Reading', [mode(state), state.tabs[0].selection], ['Reading', { start: 1, end: 3 }]); return app.shot('reading').then(() => app.click(places[2], 17)) },
    (state, app) => { same('Source', [mode(state), state.tabs[0].selection], ['Source', { start: 1, end: 3 }]); return app.shot('source').then(() => app.click(places[3], 17)) },
    (state, app) => { same('Log Analysis', [mode(state), state.log !== null], ['LogAnalysis', true]); return app.shot('logs').then(() => app.click(a, 17)) },
    (state, app) => { same('A in the log', state.panel, true); return app.shot('panel').then(() => app.click(size[0] < 900 ? 100 : a, size[0] < 900 ? 400 : 17)) },
    (state, app) => { same('A closes', state.panel, false); return app.click(places[1], 17) },
    step('ctrl-z ctrl-z', (state) => same('Editing', [mode(state), state.tabs[0].text, state.tabs[0].selection], ['Editing', 'abc', { start: 1, end: 3 }])),
  ])
  same('the history came along', state.tabs[0].text, TEXT)
  await kill(app)
}

/** Opens a list of themes at `open`, and checks what each way out leaves. `part` is its place in `state.look`. */
const themes = ({ open, row, other, before = '', part, settings = {}, size, field }) => async (folder, same) => {
  let first
  const saved = (profile) => json(profile, 'settings.json')
  const chosen = ({ dark, light_theme, document_theme, code_theme }) => [dark, light_theme, document_theme, code_theme]
  const others = (look) => look.filter((_, index) => index < part)
  const { app, state, profile } = await play(folder, { settings, before, size }, [
    async (state, app) => { first = state.look; await app.click(...open); await app.click(...row, 'hover') },
    async (state, app, { profile }) => {
      same('seen under the pointer', state.look[part] !== first[part], true)
      same('the others stay', others(state.look), others(first))
      await app.shot('preview')
      await sleep(500)
      same('nothing written', chosen(saved(profile)), [false, 'light', null, null])
      await app.click(...other, 'hover')
    },
    step('escape', (state) => same('back when the pointer leaves', state.look, first)),
    async (state, app) => { same('Escape', [state.look, state.modal], [first, before ? 'preferences' : null]); await app.click(...open) },
    // By keyboard, from the chosen theme down.
    step('down down'),
    async (state, app) => { await sleep(300) },
    step('escape', (state) => same('seen by keyboard', state.look[part] !== first[part], true)),
    async (state, app) => { same('Escape again', state.look, first); await app.click(...open) },
    step('down down enter'),
    async (state, app) => { await sleep(700) },
    async (state, app, { profile }) => {
      same('Enter chooses', [state.look[part] !== first[part], others(state.look)], [true, others(first)])
      same('and saves', JSON.stringify(saved(profile)[field]).includes(state.look[part]), true)
      first = state.look
      await app.click(...open)
      await app.click(...row)
      await sleep(600)
    },
  ])
  same('a click chooses', [state.look[part] !== first[part], JSON.stringify(saved(profile)[field]).includes(state.look[part])], [true, true])
  await kill(app)
}

// The slider of the scale in a window at 100%, from the middle of the window: it begins at 50% and ends at 150%.
const slider = (value, middle = 640) => [Math.round(middle - 168 + 5.24 * (value - 50)), 291]
const scale = (percent, size, mouse = false) => async (folder, same) => {
  const drawn = Math.round(96 * percent / 100) / 96
  const at = (value) => Math.round(value * drawn)
  // Windows may enlarge the window to its minimum size when the scale goes up.
  const pixels = size.map((side, index) => Math.max(side, at([480, 360][index])))
  const open = mouse ? [(state, app) => app.click(Math.round(state.drawn[1] * drawn) - at(153), at(17))] : []
  const { app, state, profile } = await play(folder, { size, settings: { scale: percent }, before: mouse ? '' : 'ctrl-,' }, [
    ...open,
    async (state, app) => {
      same('drawn', [near(state.drawn[0], drawn, 0.001), ...state.drawn.slice(1).map((side, index) => near(side * drawn, pixels[index], 1))], [true, true, true])
      same('Preferences', state.modal, 'preferences')
      await app.shot('preferences')
      // The reset button stays in the header, even when the preferences body scrolls.
      const [, width] = state.drawn
      const card = Math.min(820, width - 32)
      await app.click(at((width + card) / 2 - 66), at(78))
      await sleep(300)
    },
    async (state, app) => { same('back to 100%', state.drawn, [1, ...pixels]); await app.shot('back'); await sleep(500) },
  ])
  same('saved', json(profile, 'settings.json').scale, 100)
  await kill(app)
}

// The close button, ten pages, the language and the slider: the button of 100% is off at 100%.
const TO_SLIDER = 'tab '.repeat(13).trim()
/** From the open Preferences to the slider and through its values with the keyboard alone. */
const keys = (size) => async (folder, same) => {
  const at = (what, value) => (state, app, { profile }) => { same(what, [near(state.drawn[0], Math.round(96 * value / 100) / 96, 0.001), json(profile, 'settings.json').scale], [true, value]); return app.shot(`at-${value}`) }
  const { app, state, profile } = await play(folder, { size, before: 'ctrl-,' }, [
    step(TO_SLIDER),
    step('right', (state, app) => app.shot('focus')),
    step('right', at('Right', 105)),
    step('pageup', at('Right again', 110)),
    step('home', at('Page Up stops at the end', 150)),
    step('left', at('Home', 50)),
    step('down', at('Left stops at the start', 50)),
    step('up pageup left', at('Down stops at the start', 50)),
    step('end', at('Up, Page Up and Left', 100)),
    // Before the slider in the order of Tab comes its own button for 100%.
    step('shift-tab enter', at('End', 150)),
    async () => { await sleep(500) },
  ])
  same('the button of 100%', [state.drawn[0], state.modal, json(profile, 'settings.json').scale], [1, 'preferences', 100])
  await kill(app)
}

/** The dialog of Windows that opens files. Only its own controls get messages; see `file-dialog` in the probe. */
const dialog = async (app, action = '') => { const { event, ...told } = await app.ask(`file-dialog ${action}`, 'file-dialog'); return told }

await runCases('homologation', {
  views: views([1280, 840], [READING, EDITING, SOURCE, LOGS], A),
  'views-narrow': views([640, 720], [368, 390, 412, 434], 519),
  async 'views-log-file'(folder, same) {
    const { app, state } = await play(folder, { files: ['x.log'] }, [
      async (state, app) => { same('opens', mode(state), 'LogAnalysis'); await app.click(EDITING, 17, 'hover'); await sleep(900); await app.shot('why'); await app.click(EDITING, 17) },
      async (state, app) => { same('Editing does not apply', mode(state), 'LogAnalysis'); await app.click(SOURCE, 17) },
      async (state, app) => { same('Source', mode(state), 'Source'); await app.click(READING, 17) },
    ])
    same('Reading', mode(state), 'Reading')
    await kill(app)
  },
  async 'panel-over-modes'(folder, same) {
    const { app, state } = await play(folder, {}, [
      (state, app) => app.click(A, 17),
      async (state, app) => { same('Editing', state.panel, true); await app.shot('editing'); await app.click(READING, 17) },
      async (state, app) => { same('Reading keeps it', [mode(state), state.panel], ['Reading', true]); await app.shot('reading'); await app.click(1050, 153) },
      async (state, app) => { same('no change while reading', state.tabs[0].text, TEXT); await app.click(A, 17) },
    ])
    same('closes', state.panel, false)
    await kill(app)
  },
  'theme-palette': themes({ open: [PALETTE, 17], row: [1100, 249], other: [600, 600], part: 0, field: 'light_theme' }),
  'theme-panel': themes({ open: [1150, 852], row: [1130, 994], other: [600, 300], part: 1, size: [1280, 1100], settings: { panel: true }, field: 'document_theme' }),
  'theme-code': themes({ open: [960, 274], row: [1000, 551], other: [600, 760], part: 2, before: 'ctrl-, click:296,184', field: 'code_theme' }),
  async 'menu-file'(folder, same) {
    const row = (index) => 137 + 26 * index
    const { app, state, docs } = await play(folder, { settings: { side: 'Files' } }, [
      async (state, app) => { await app.click(90, row(3) + 0, 'rclick'); await app.shot('menu'); await app.click(120, row(3) + 15) },
      // The rows: last.md, note.md, other.md, x.log
      async (state, app) => { same('Open', state.tabs.map((tab) => tab.name), ['note.md', 'x.log']); await app.click(90, row(2), 'rclick'); await app.click(120, row(2) + 48); await app.shot('naming') },
      step('ctrl-a type:renamed enter'),
      async (state, app, { docs }) => { same('Rename', fs.readdirSync(docs).sort(), ['last.md', 'note.md', 'renamed.md', 'x.log']); await app.click(90, row(1), 'rclick'); await app.click(120, row(1) + 73); same('asks', (await app.ask(`answer 2 ${path.join(folder, 'question.bmp')}`, 'answer')).done, true) },
      async (state, app, { docs }) => { same('given up', [fs.existsSync(path.join(docs, 'note.md')), state.tabs.length], [true, 2]) },
    ])
    same('texts', [fs.readFileSync(path.join(docs, 'note.md'), 'utf8'), ...state.tabs.map((tab) => [tab.text, tab.dirty])], [TEXT, [TEXT, false], ['2026-01-01 INFO a\n', false]])
    await kill(app)
  },
  async 'menu-heading'(folder, same) {
    const without = TEXT.slice(0, TEXT.indexOf('## Part one')) + TEXT.slice(TEXT.indexOf('## Part two'))
    const remove = async (app, answer) => { await app.click(80, 141, 'rclick'); await app.shot('menu'); await app.click(140, 240); same('asks', (await app.ask(`answer ${answer} ${path.join(folder, 'question.bmp')}`, 'answer')).done, true); await sleep(500) }
    const { app, state, docs } = await play(folder, {}, [
      async (state, app) => { await app.click(80, 141, 'rclick'); await app.click(140, 157) },
      async (state, app) => { same('Go to section', state.tabs[0].text, TEXT); await remove(app, 2) },
      async (state, app) => { same('given up', state.tabs[0].text, TEXT); await remove(app, 1) },
      step('ctrl-z', (state) => same('removed', [state.tabs[0].text, state.tabs[0].dirty], [without, true])),
      async (state, app) => { same('undone', state.tabs[0].text, TEXT); await app.click(SOURCE, 17); await remove(app, 1) },
      step('ctrl-z', (state) => same('removed from the source', state.tabs[0].text, without)),
      async (state, app) => { same('undone in the source', state.tabs[0].text, TEXT); await app.click(READING, 17); await app.click(80, 141, 'rclick'); await app.shot('reading'); await app.click(140, 240) },
    ])
    same('nothing while reading', state.tabs[0].text, TEXT)
    same('the file', fs.readFileSync(path.join(docs, 'note.md'), 'utf8'), TEXT)
    await kill(app)
  },
  'scale-50': scale(50, [1280, 840]),
  'scale-150': scale(150, [1280, 840]),
  // A laptop of 1366 x 768 pixels, with the task bar.
  'scale-150-laptop': scale(150, [1366, 720]),
  'scale-150-small': scale(150, [760, 560]),
  'scale-150-compact': scale(150, [480, 480], true),
  async 'scale-choose'(folder, same) {
    let place
    const all = Array.from({ length: 21 }, (_, index) => 50 + 5 * index)
    let { app, state, profile } = await play(folder, { before: 'ctrl-,' }, [
      async (state, app) => { await app.click(...slider(125), 'hover'); await app.shot('slider'); await app.click(...slider(125)) },
      async (state, app) => { same('chosen with the mouse', state.drawn[0] > 1.2, true); await sleep(600); await app.shot('chosen') },
    ])
    const saved = json(profile, 'settings.json').scale
    same('offered', all.includes(saved) && saved !== 100, true)
    same('the one under the pointer', saved, 125)
    same('exact', near(state.drawn[0], saved / 100, 0.01), true)
    await app.ask('close', 'closed')
    place = json(profile, 'session.json').bounds
    same('the window keeps its size', near(place[2], 1280) && near(place[3], 840), true)
    // The next start draws at the same scale and at the same size on the screen; the keyboard goes back to 100%.
    ;({ app, state } = await play(folder, { fresh: false }, [
      step('ctrl-alt-0', (state) => same('after a restart', [near(state.drawn[0], saved / 100, 0.01), near(state.drawn[1] * state.drawn[0], 1280)], [true, true])),
      async () => { await sleep(700) },
    ]))
    same('100% by keyboard', [state.drawn[0], json(profile, 'settings.json').scale], [1, 100])
    await kill(app)
  },
  async 'scale-drag'(folder, same) {
    const saved = (profile) => json(profile, 'settings.json').scale
    const drag = async (app, ...values) => { await app.ask(`drag ${values.flatMap((value) => slider(value)).join(' ')}`, 'drag'); await sleep(700) }
    const { app, state } = await play(folder, { before: 'ctrl-,' }, [
      (state, app) => drag(app, 100, 110, 140, 70, 50),
      step('ctrl-alt-0', (state, app, { profile }) => same('to the start', [near(state.drawn[0], 0.5, 0.001), saved(profile)], [true, 50])),
      (state, app) => { same('back', state.drawn[0], 1); return drag(app, 100, 60, 90, 150) },
      step('ctrl-alt-0', (state, app, { profile }) => same('to the end', [near(state.drawn[0], 1.5, 0.001), saved(profile)], [true, 150])),
      // Let go outside the slider and past its end: it still ends there.
      async (state, app) => { await app.ask(`drag ${[...slider(100), ...slider(120), 1100, 700].join(' ')}`, 'drag'); await sleep(700) },
      step('ctrl-alt-0', (state, app, { profile }) => same('let go outside', [near(state.drawn[0], 1.5, 0.001), saved(profile)], [true, 150])),
      async () => { await sleep(500) },
    ])
    same('100% again', state.drawn[0], 1)
    await kill(app)
  },
  'scale-keys': keys([1280, 840]),
  'scale-keys-narrow': keys([640, 720]),
  async 'scale-maximized'(folder, same) {
    let full
    const { app, state } = await play(folder, {}, [
      async (state, app) => { await app.ask('size max', 'size'); await sleep(500) },
      async (state, app) => { full = state.drawn; await app.shot('before') },
      step('ctrl-,'),
      async (state, app) => { const middle = state.drawn[1] / 2; await app.click(...slider(150, middle)); await sleep(500); await app.shot('after') },
      step('ctrl-alt-0', (state) => same('same pixels', [state.drawn[0] !== 1, near(state.drawn[1] * state.drawn[0], full[1], 1), near(state.drawn[2] * state.drawn[0], full[2], 1)], [true, true, true])),
      async () => { await sleep(500) },
    ])
    same('and back', state.drawn, full)
    await kill(app)
  },
  async 'open-dialog'(folder, same) {
    const names = (state) => state.tabs.map((tab) => tab.name)
    const count = async (app) => (await app.ask('dialogs', 'dialogs')).count
    const { app, state } = await play(folder, {}, [
      step('ctrl-o', (state, app, { docs }) => { for (const name of ['settings.ini', 'plain.txt', 'table.csv', 'photo.png']) fs.writeFileSync(path.join(docs, name), 'invented\n') }),
      async (state, app, { docs }) => {
        await dialog(app, `name ${docs}`)
        const first = await dialog(app)
        await dialog(app, `picture ${path.join(folder, 'supported.bmp')}`)
        const label = (text) => text.replace(/ \(.*/, '')
        same('starts with what is supported', [first.chosen, first.filters?.map(label)], [0, ['Supported files', 'Markdown files', 'Plain text files', 'Log files', 'Configuration files', 'All files']])
        // Explorer may hide the extensions.
        const files = (told) => told.files?.map((name) => path.parse(name).name).sort()
        same('lists what is supported', files(first), ['last', 'note', 'other', 'plain', 'settings', 'x'])
        await dialog(app, 'filter 5')
        same('lists all files', files(await dialog(app)), ['last', 'note', 'other', 'photo', 'plain', 'settings', 'table', 'x'])
        await dialog(app, `picture ${path.join(folder, 'all.bmp')}`)
        await dialog(app, 'filter 3')
        same('lists logs', files(await dialog(app)), ['x'])
        await dialog(app, 'cancel')
        same('gone', await count(app), 0)
      },
      step('ctrl-o', (state) => same('cancelled', [names(state), state.modal, state.message], [['note.md'], null, ''])),
      async (state, app, { docs }) => { await dialog(app, `name ${docs}`); await dialog(app, 'name "other.md" "x.log" "table.csv"'); await sleep(500) },
      async (state, app, { docs }) => {
        same('several at once', names(state).sort(), ['note.md', 'other.md', 'table.csv', 'x.log'])
        let free = true
        try { fs.renameSync(path.join(docs, 'photo.png'), path.join(docs, 'photo2.png')); fs.mkdirSync(path.join(docs, 'inner')); fs.rmdirSync(path.join(docs, 'inner')) } catch { free = false }
        same('the folder is not held', free, true)
      },
      // A held key asks again and again before the first dialog is there.
      step('ctrl-o ctrl-o ctrl-o'),
      async (state, app) => {
        await dialog(app)
        same('one dialog at a time', await count(app), 1)
        for (let left = 5; left && await count(app); left--) await dialog(app, 'cancel')
        await sleep(500)
        same('and no other after it', await count(app), 0)
      },
      step('ctrl-o', (state) => same('still the same tabs', state.tabs.length, 4)),
      async (state, app) => { same('opens again', (await dialog(app)).done, true) },
    ])
    same('closes with the dialog open', (await app.ask('close', 'closed')).clean, true)
  },
  async 'board-moves'(folder, same) {
    const drag = async (app, ...path) => { await app.ask(`drag ${path.join(' ')}`, 'drag'); await sleep(400) }
    const { app, state } = await play(folder, { guide: true, files: [] }, [
      async (state, app) => { same('opens in the middle', [state.modal, state.guide], ['welcome', [0, 0]]); await app.shot('middle'); await drag(app, 700, 80, 697, 80, 650, 100, 560, 160) },
      async (state, app) => { same('follows the pointer', [near(state.guide[0], -140), near(state.guide[1], 80)], [true, true]); await app.shot('moved'); await drag(app, 560, 160, 557, 160, 400, 400, -900, 3000) },
      async (state, app) => { same('stays within reach', state.guide, [-174, 520]); await app.shot('corner'); await app.ask('size 760 560', 'size'); await sleep(500) },
      async (state, app) => { await app.shot('smaller'); const [, , height] = state.drawn; same('and in a smaller window', [state.guide[0], 44 + state.guide[1]], [0, height - 276]); await drag(app, 240, Math.round(68 + state.guide[1]), 300, 120, 400, 40) },
      async (state, app) => { same('not over the title bar', near(state.guide[1], -10), true); await app.shot('top') },
      step('tab enter', () => {}),
      (state) => same('the keyboard still belongs to it', state.modal, 'welcome'),
      step('escape'),
      step('ctrl-shift-p type:welcome space type:guide enter', (state) => same('Escape', state.modal, null)),
    ])
    same('opens in the middle again', [state.modal, state.guide], ['welcome', [0, 0]])
    await kill(app)
  },
})
