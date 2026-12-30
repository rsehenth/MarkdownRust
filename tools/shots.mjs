// node shots.mjs [scene...]: pictures of the interface in results/shots, on the private desktop and with
// disposable profiles. The documents are copies of the invented ones in fixtures/ and assets/welcome/.
import fs from 'node:fs'
import path from 'node:path'
import { rust, sleep } from './launch.mjs'
import { RESULTS, ROOT } from './paths.mjs'

const guide = (name) => path.join(ROOT, 'assets/welcome', name)
const fixture = (name) => path.join(ROOT, 'fixtures', name)
const light = { follow_system: false, dark: false, language: 'en' }
const dark = { ...light, dark: true }
const typical = [guide('en.md'), fixture('sample.md'), fixture('reading.md')]
const SCENES = {
  light: { files: [...typical, guide('demo-en.md')], settings: { ...light, panel: true } },
  dark: { files: [...typical, guide('demo-en.md')], settings: { ...dark, panel: true } },
  pt: { files: [guide('pt.md')], settings: { ...light, language: 'pt', panel: true, line_guides: true } },
  es: { files: [guide('es.md')], settings: { ...light, language: 'es' }, keys: 'ctrl-alt-r' },
  source: { files: [guide('demo-en.md')], settings: dark, keys: 'ctrl-e' },
  narrow: { files: typical, settings: light, size: [640, 720] },
  overlay: { files: typical, settings: light, size: [640, 720], keys: 'ctrl-alt-a' },
  empty: { files: [], settings: { ...light, recent: ['C:\\Notes\\plan.md', 'C:\\Notes\\2026\\ideas.md'] } },
  find: { files: [guide('en.md')], settings: light, keys: 'ctrl-r type:document f3' },
  findsource: { files: [guide('en.md')], settings: dark, keys: 'ctrl-e ctrl-f type:document f3' },
  'save-as-light': { files: [guide('en.md')], settings: light, saveDialog: true },
  'save-as-dark': { files: [guide('en.md')], settings: dark, saveDialog: true },
  'save-as-narrow': { files: [guide('en.md')], settings: light, size: [640, 720], saveDialog: true },
  'save-as-pt': { files: [guide('pt.md')], settings: { ...light, language: 'pt' }, saveDialog: true },
  focus: { files: [guide('en.md')], settings: dark, keys: 'ctrl-shift-f11 pagedown' },
  menu: { files: [guide('en.md')], settings: light },
  format: { files: [guide('en.md')], settings: light, keys: 'down down ctrl-shift-right' },
  wide: { files: [guide('demo-en.md')], settings: { ...light, layout: 'Technical', document_theme: 'nord' } },
  logs: { files: [fixture('sample.log')], settings: { ...dark, outline: false } },
  'logs-light': { files: [fixture('sample.log')], settings: { ...light, outline: false } },
  'logs-narrow': { files: [fixture('sample.log')], settings: { ...dark, outline: false }, size: [680, 720] },
  'logs-pt': { files: [fixture('sample.log')], settings: { ...light, language: 'pt', outline: false } },
  palette: { files: typical, settings: dark, keys: 'ctrl-shift-p type:log' },
  prefs: { files: typical, settings: light, keys: 'ctrl-,' },
  'prefs-dark': { files: typical, settings: dark, keys: 'ctrl-,' },
  'prefs-50': { files: typical, settings: { ...light, scale: 50 }, size: [760, 560], keys: 'ctrl-,' },
  'prefs-150': { files: typical, settings: { ...light, scale: 150 }, size: [760, 560], keys: 'ctrl-,' },
  'prefs-pt': { files: typical, settings: { ...light, language: 'pt', scale: 115 }, size: [640, 720], keys: 'ctrl-,' },
  associations: { files: [], settings: light, keys: 'prefs:associations' },
  'associations-dark': { files: [], settings: dark, keys: 'prefs:associations' },
  'associations-narrow': { files: [], settings: { ...light, language: 'pt' }, size: [640, 720], keys: 'prefs:associations' },
  searchopen: { files: typical, settings: light, keys: 'ctrl-shift-f type:Markdown' },
  bookmarks: { files: typical, settings: light, keys: 'ctrl-alt-b ctrl-shift-b' },
  stage4: { files: [fixture('stage4.md')], settings: { ...light, outline: false } },
  'stage4-dark': { files: [fixture('stage4.md')], settings: { ...dark, outline: false } },
  'stage4-charts': { files: [fixture('stage4.md')], settings: { ...light, outline: false }, keys: 'wait:drawn ctrl-end' },
  'stage4-charts-dark': { files: [fixture('stage4.md')], settings: { ...dark, outline: false }, keys: 'wait:drawn ctrl-end' },
  quick: { files: [guide('en.md')], settings: { ...light, outline: false }, keys: 'ctrl-end enter enter type:/' },
  'quick-dark': { files: [guide('pt.md')], settings: { ...dark, language: 'pt', outline: false }, keys: 'ctrl-end enter enter type:/' },
  'quick-narrow': { files: [guide('en.md')], settings: { ...light, outline: false }, size: [640, 720], keys: 'ctrl-end enter enter type:/table' },
  table: { files: [guide('en.md')], settings: { ...light, outline: false, panel: true }, keys: 'ctrl-end enter enter type:/table enter type:Item tab type:Qty tab type:Notes tab type:Paper' },
  export: { files: [guide('en.md')], settings: { ...light, export: { page: 'Custom' } }, keys: 'ctrl-alt-e' },
  'export-dark': { files: [guide('pt.md')], settings: { ...dark, language: 'pt', export: { header: { cells: 'Three' } } }, keys: 'ctrl-alt-e click:717,120' },
  'export-narrow': { files: [guide('es.md')], settings: { ...light, language: 'es', export: { own_font: true } }, size: [480, 640], keys: 'ctrl-alt-p click:103,120' },
  files: { files: [guide('en.md')], settings: { ...light, side: 'Files' }, tree: true },
  'files-dark': { files: [guide('pt.md')], settings: { ...dark, language: 'pt', side: 'Files' }, tree: true, keys: 'rclick:100,108' },
  'files-narrow': { files: [guide('es.md')], settings: { ...light, language: 'es', side: 'Files' }, size: [760, 720], tree: true, keys: 'ctrl-j' },
  'files-none': { files: [], settings: { ...light, side: 'Files' } },
  search: { files: [guide('en.md')], settings: light, tree: true, keys: 'ctrl-shift-f type:garden enter' },
  'search-dark': { files: [guide('es.md')], settings: { ...dark, language: 'es' }, tree: true, keys: 'ctrl-shift-f type:garden enter' },
  'theme-import': { files: [guide('en.md')], settings: light, keys: 'theme:Sea.theme.css' },
  'theme-own': { files: [guide('pt.md')], settings: { ...light, language: 'pt' }, keys: 'theme:Sea.theme.css ctrl-, click:300,192' },
  spelling: { files: [guide('pt.md')], settings: { ...light, language: 'pt', outline: false, spelling: true, spelling_language: 'pt-BR' }, keys: 'ctrl-home end enter enter type:Um_teste space type:computadro space type:novo type:. rclick:390,198' },
  'spelling-taught': { files: [guide('pt.md')], settings: { ...light, language: 'pt', outline: false, spelling: true, spelling_language: 'pt-BR' }, keys: 'ctrl-home end enter enter type:Um_teste space type:computadro space type:novo type:. rclick:390,198 click:470,280' },
  'spelling-fixed': { files: [guide('pt.md')], settings: { ...light, language: 'pt', outline: false, spelling: true, spelling_language: 'pt-BR' }, keys: 'ctrl-home end enter enter type:Um_teste space type:computadro space type:novo type:. rclick:390,198 click:446,217' },
  privacy: { files: [guide('en.md')], settings: { ...light, plantuml_online: true }, keys: 'ctrl-, click:300,294' },
  'privacy-dark': { files: [guide('pt.md')], settings: { ...dark, language: 'pt' }, keys: 'ctrl-, click:300,294' },
  'prefs-spelling': { files: [guide('es.md')], settings: { ...light, language: 'es', spelling: true, words: ['Rustáceo', 'markdown'] }, keys: 'ctrl-, click:300,260' },
  board: { files: [], settings: light, guide: 'board' },
  'board-dark': { files: [], settings: { ...dark, language: 'pt' }, guide: 'board' },
  'board-es': { files: [guide('es.md')], settings: { ...light, language: 'es' }, guide: 'board' },
  'board-narrow': { files: [], settings: light, size: [640, 720], guide: 'board' },
  'board-small': { files: [], settings: { ...dark, language: 'es' }, size: [480, 480], guide: 'board' },
  news: { files: [guide('en.md')], settings: light, guide: 'news' },
  'news-dark': { files: [guide('pt.md')], settings: { ...dark, language: 'pt' }, guide: 'news' },
  'news-narrow': { files: [guide('es.md')], settings: { ...light, language: 'es' }, size: [480, 640], guide: 'news' },
  'prefs-updates': { files: [guide('en.md')], settings: light, keys: 'ctrl-, click:300,362' },
  'prefs-updates-dark': { files: [guide('pt.md')], settings: { ...dark, language: 'pt' }, keys: 'ctrl-, click:300,362' },
  'prefs-updates-narrow': { files: [guide('es.md')], settings: { ...light, language: 'es' }, size: [640, 720], keys: 'ctrl-, click:100,362' },
  about: { files: [guide('en.md')], settings: light, keys: 'ctrl-shift-p type:about enter' },
  'about-dark': { files: [guide('en.md')], settings: dark, keys: 'ctrl-shift-p type:about enter' },
  'about-pt': { files: [guide('pt.md')], settings: { ...light, language: 'pt' }, keys: 'ctrl-shift-p type:sobre enter' },
  'about-es': { files: [guide('es.md')], settings: { ...dark, language: 'es' }, keys: 'ctrl-shift-p type:acerca enter' },
  'about-narrow': { files: [guide('en.md')], settings: light, size: [480, 640], keys: 'ctrl-shift-p type:about enter' },
}

// Places are pixels of a 1280 by 840 window at 100 %.
const CLICKS = { menu: [[1082, 17], [53, 17]], format: [[1159, 17], [1050, 153], [1200, 127]] }

const SEA = `:root { --editorBgColor: #06283d; --editorColor: #dff6ff; --themeColor: #47b5ff; --sideBarBgColor: #041d2d;
  --floatBgColor: #0a3550; --headingColor: #ffd36e; --codeBgColor: #0a3550; --codeBlockBgColor: #041d2d; }
.token.keyword { color: #ffd36e } .mu-editor h1 { letter-spacing: 1px }`

/** Invented documents in folders, for the scenes of the side panel. */
function sample(folder) {
  const root = path.join(folder, 'Notes')
  const write = (name, text) => {
    fs.mkdirSync(path.dirname(path.join(root, name)), { recursive: true })
    fs.writeFileSync(path.join(root, name), text)
  }
  write('Projects/garden.md', '# Garden\n\nWater the garden before the sun is high.\n')
  write('Projects/kitchen.md', '# Kitchen\n\nA window to the garden.\n')
  write('Recipes/bread.md', '# Bread\n')
  write('ideas.md', '# Ideas\n\n- A path through the garden, with a very long line that does not fit in the panel\n- Garden chairs\n')
  write('today.txt', 'Buy seeds for the garden\n')
  write('server.log', '2026-01-01 INFO started\n')
  const gone = path.join(folder, 'Removed drive')
  return { folders: [root, gone], unfolded: [root, path.join(root, 'Projects'), gone] }
}

async function shoot(name) {
  const { files, settings, size = [1280, 840], keys = '', tree, guide, saveDialog } = SCENES[name]
  const folder = path.join(RESULTS, 'shots', name)
  const profile = path.join(folder, `profile-${process.pid}`)
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify(settings))
  fs.writeFileSync(path.join(profile, 'session.json'), JSON.stringify({ bounds: [40, 40, ...size], ...(tree ? sample(folder) : {}) }))
  if (guide === 'board') fs.writeFileSync(path.join(profile, 'guide.json'), '{}')
  const copies = files.map((file) => {
    const copy = path.join(folder, path.basename(file))
    fs.copyFileSync(file, copy)
    return copy
  })
  if (files.length) fs.copyFileSync(fixture('picture.svg'), path.join(folder, 'picture.svg'))
  const report = path.join(profile, 'report.json')
  if (keys.includes('theme:')) fs.writeFileSync(path.join(profile, 'Sea.theme.css'), SEA)
  const run = rust(...copies, '--profile', profile, '--drive', report, '--keys', saveDialog ? 'ctrl-shift-s' : keys, ...(guide ? ['--guide'] : []))
  if (saveDialog) {
    try {
      const output = path.join(RESULTS, 'shots', `${name}.bmp`)
      if (!(await run.ask(`file-dialog picture ${output}`, 'file-dialog')).done) throw new Error(`Could not capture ${name}`)
      const canceled = await run.ask('file-dialog cancel', 'file-dialog')
      if (!canceled.done) throw new Error(`Could not cancel ${name}`)
    } finally {
      await run.ask('kill', 'killed')
    }
    console.log(name, 'done')
    return
  }
  if (keys.startsWith('wait:drawn')) {
    // The place of the end is only known after the diagrams are drawn.
    const mark = path.join(profile, 'report.drawn')
    for (let i = 0; i < 400 && !fs.existsSync(mark); i++) await sleep(50)
    await sleep(1500)
    fs.rmSync(mark)
  }
  for (let i = 0; i < 400 && !fs.existsSync(report); i++) await sleep(50)
  const result = fs.existsSync(report) ? fs.readFileSync(report, 'utf8') : 'no report'
  for (const [x, y] of CLICKS[name] ?? []) {
    await run.ask(`click ${x} ${y}`, 'click')
    await sleep(600)
  }
  await run.ask(`picture ${path.join(RESULTS, 'shots', `${name}.bmp`)}`, 'picture')
  await run.ask('kill', 'killed')
  console.log(name, result.length > 9 ? 'done' : result)
}

const wanted = process.argv.slice(2)
const queue = wanted.length ? wanted : Object.keys(SCENES)
// Four at a time: more would make them wait for the graphics card.
await Promise.all(Array.from({ length: 4 }, async () => {
  while (queue.length) await shoot(queue.shift())
}))
