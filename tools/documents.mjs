// node documents.mjs [case...]: opening, saving and editing at their edges, in the real window. MR_EXE chooses the build.
// Invented documents, disposable profiles and the private desktop. The clipboard is never used.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { drive, launch, runCases, sleep } from './launch.mjs'
import { RUST_EXE } from './paths.mjs'

const BASE = { follow_system: false, language: 'en' }
const settings = (folder, more = {}) => {
  const profile = path.join(folder, 'profile')
  fs.mkdirSync(profile, { recursive: true })
  fs.writeFileSync(path.join(profile, 'settings.json'), JSON.stringify({ ...BASE, ...more }))
  return profile
}
const file = (folder, name, body) => {
  const place = path.join(folder, name)
  fs.writeFileSync(place, body)
  return place
}
/** Runs and closes; the answer is the last state. */
const run = async (profile, options) => {
  const { app, state } = await drive(profile, options)
  await app.ask('kill', 'killed')
  return state
}
const shown = (state) => state.tabs[state.active]

await runCases(`documents-${process.pid}`, {
  // Typing in the document while the bar searches a word with an accent.
  async 'find-source-typing'(folder, same) {
    const own = file(folder, 'a.md', '# A\n\na\u00e7\u00e3o um\n\nfim\n')
    const state = await run(settings(folder), { files: [own], keys: 'ctrl-e ctrl-f type:a\u00e7\u00e3o click:700,500 ctrl-end type:XYZ' })
    same('text', shown(state).text, '# A\n\na\u00e7\u00e3o um\n\nfim\nXYZ')
  },
  // Each letter of the query looks from the same place, so the first match stays chosen.
  async 'find-source-first'(folder, same) {
    const own = file(folder, 'a.md', 'a\u00e7\u00e3o um a\u00e7\u00e3o dois a\u00e7\u00e3o\n')
    const state = await run(settings(folder), { files: [own], keys: 'ctrl-e ctrl-home ctrl-f type:a\u00e7\u00e3o' })
    same('selection', shown(state).selection, { start: 0, end: 6 })
  },
  async 'save-as-canceled'(folder, same) {
    const own = file(folder, 'a.md', 'one\r\ntwo\nthree\r\n')
    const state = await run(settings(folder), {
      files: [own], keys: 'ctrl-end type:x ctrl-shift-s wait:dialog wait:after', steps: {
        async dialog(_, app) {
          same('dialog', (await app.ask(`file-dialog name ${path.join(folder, 'b.md')}`, 'file-dialog')).done, true)
          same('question', (await app.ask('answer 2', 'answer')).done, true)
          await sleep(1500)
        },
      },
    })
    const { name, dirty, missing, changed } = shown(state)
    same('tab', { name, dirty, missing, changed }, { name: 'a.md', dirty: true, missing: false, changed: false })
    same('new file', fs.existsSync(path.join(folder, 'b.md')), false)
  },
  async 'save-dialog-cancel'(folder, same) {
    const own = file(folder, 'a.cfg', 'section=demo\n')
    const state = await run(settings(folder), {
      files: [own], keys: 'ctrl-end type:x ctrl-shift-s ctrl-shift-s wait:dialog', steps: {
        async dialog(_, app) {
          const picker = await app.ask('file-dialog', 'file-dialog')
          same('extension filters', picker.filters?.map((label) => label.match(/\(\*\.(\w+)\)/)?.[1] ?? label.split(' (')[0]),
            ['md', 'markdown', 'mdown', 'mkd', 'mkdn', 'txt', 'text', 'log', 'ini', 'cfg', 'conf', 'All files'])
          same('current extension selected', picker.chosen, 9)
          same('single picker', (await app.ask('dialogs', 'dialogs')).count, 1)
          same('canceled', (await app.ask('file-dialog cancel', 'file-dialog')).done, true)
        },
      },
    })
    same('tab', { name: shown(state).name, dirty: shown(state).dirty }, { name: 'a.cfg', dirty: true })
    same('original bytes', fs.readFileSync(own, 'utf8'), 'section=demo\n')
    same('files', fs.readdirSync(folder).sort(), ['a.cfg', 'profile'])
  },
  async 'save-dialog-extensions'(folder, same) {
    const bytes = Buffer.from('\ufeff# Ação\r\n\r\n**texto**', 'utf16le')
    const own = file(folder, 'a.markdown', bytes)
    // Dots in folders are irrelevant. Typing a suffix wins over the selected filter.
    const dotted = path.join(folder, 'v1.2')
    fs.mkdirSync(dotted)
    const cases = [
      ['log', 'first', 'first.log'],
      ['txt', 'typed.custom', 'typed.custom'],
      ['md', 'explicit.TEXT', 'explicit.TEXT'],
      ['All files', 'just-a-name', 'just-a-name'],
      ['conf', 'settings', 'settings.conf'],
    ]
    for (const [index, [filter, input, expected]] of cases.entries()) {
      const state = await run(settings(path.join(folder, `case-${index}`)), {
        files: [own], keys: 'ctrl-shift-s wait:dialog', steps: {
          async dialog(_, app) {
            const picker = await app.ask('file-dialog', 'file-dialog')
            same('default uses original suffix', picker.chosen, 1)
            const chosen = picker.filters?.findIndex((label) => label.split(' (')[0] === filter || label.endsWith(`(*.${filter})`))
            same('selected', (await app.ask(`file-dialog filter ${chosen}`, 'file-dialog')).done, true)
            same('name submitted', (await app.ask(`file-dialog name ${path.join(dotted, input)}`, 'file-dialog')).done, true)
          },
        },
      })
      same(`tab for ${input}`, shown(state).name, expected)
      const target = path.join(dotted, expected)
      same(`exact UTF-16LE BOM, CRLF and content for ${input}`, fs.existsSync(target) && fs.readFileSync(target).equals(bytes), true)
    }
    same('no extra destinations', fs.readdirSync(dotted).sort(), cases.map((c) => c[2]).sort())
    same('original bytes', fs.readFileSync(own).equals(bytes), true)
  },
  async 'save-dialog-mixed-copy'(folder, same) {
    const bytes = Buffer.from('\ufeffAção\r\nTwo\nThree\rFour', 'utf8')
    const own = file(folder, 'a.txt', bytes)
    const target = path.join(folder, 'b.txt')
    const state = await run(settings(folder), {
      files: [own], keys: 'ctrl-shift-s wait:dialog', steps: {
        async dialog(_, app) {
          same('name submitted', (await app.ask(`file-dialog name ${target}`, 'file-dialog')).done, true)
        },
      },
    })
    same('tab', shown(state).name, 'b.txt')
    same('source', fs.readFileSync(own).equals(bytes), true)
    same('exact mixed CRLF/LF/CR bytes', fs.existsSync(target) && fs.readFileSync(target).equals(bytes), true)
  },
  async 'save-dialog-explicit-collision'(folder, same) {
    const own = file(folder, 'note.md', 'original\n')
    const target = file(folder, 'existing.custom', 'keep these bytes\n')
    const state = await run(settings(folder), {
      files: [own], keys: 'ctrl-end type:x ctrl-shift-s wait:dialog', steps: {
        async dialog(_, app) {
          same('name submitted', (await app.ask(`file-dialog name ${target}`, 'file-dialog')).done, true)
          same('confirmation canceled', (await app.ask('answer 2', 'answer')).done, true)
        },
      },
    })
    same('destination bytes', fs.readFileSync(target, 'utf8'), 'keep these bytes\n')
    same('original bytes', fs.readFileSync(own, 'utf8'), 'original\n')
    same('tab', { name: shown(state).name, dirty: shown(state).dirty }, { name: 'note.md', dirty: true })
  },
  // A name without an extension is still a Markdown document, and what has the full name is not replaced without a question.
  async 'save-new-name'(folder, same) {
    const own = file(folder, 'notes.md', 'mine\n')
    const state = await run(settings(folder), {
      keys: 'ctrl-t type:x ctrl-s wait:dialog wait:after', steps: {
        async dialog(_, app) {
          same('dialog', (await app.ask(`file-dialog name ${path.join(folder, 'notes')}`, 'file-dialog')).done, true)
          same('question', (await app.ask('answer 1', 'answer')).done, true)
          await sleep(1500)
        },
      },
    })
    same('tab', { name: shown(state).name, mode: shown(state).mode, dirty: shown(state).dirty }, { name: 'notes.md', mode: 'Editing', dirty: false })
    same('file', fs.readFileSync(own, 'utf8').startsWith('x'), true)
  },
  async 'save-same-bytes-collision'(folder, same) {
    const original = 'same bytes\n'
    const own = file(folder, 'a.md', original)
    const target = file(folder, 'b.md', original)
    const state = await run(settings(folder), {
      files: [own], keys: 'ctrl-end type:x ctrl-shift-s wait:dialog', steps: {
        async dialog(_, app) {
          same('dialog', (await app.ask(`file-dialog name ${path.join(folder, 'b')}`, 'file-dialog')).done, true)
          same('question', (await app.ask('answer 2', 'answer')).done, true)
        },
      },
    })
    same('tab', { name: shown(state).name, dirty: shown(state).dirty }, { name: 'a.md', dirty: true })
    same('destination bytes', fs.readFileSync(target, 'utf8'), original)
    same('original bytes', fs.readFileSync(own, 'utf8'), original)
  },
  async 'start-with-folder'(folder, same) {
    const profile = settings(folder)
    const own = file(folder, 'a.md', 'text of a\n')
    fs.writeFileSync(path.join(profile, 'session.json'), JSON.stringify({ open: [own], active: 0 }))
    const inside = path.join(folder, 'notes')
    fs.mkdirSync(inside)
    const state = await run(profile, { files: [inside], keys: '' })
    same('shown', { waiting: shown(state)?.waiting, text: shown(state)?.text }, { waiting: false, text: 'text of a\n' })
  },
  async 'same-file-other-case'(folder, same) {
    const own = file(folder, 'a.md', 'text\n')
    const state = await run(settings(folder), { files: [own, path.join(folder, 'A.MD')], keys: 'ctrl-end type:x' })
    same('tabs', state.tabs.length, 1)
  },
  // Saving by itself never changes line endings without a question.
  async 'autosave-mixed'(folder, same) {
    const body = 'one\r\ntwo\nthree\r\n'
    const own = file(folder, 'a.md', body)
    const state = await run(settings(folder, { auto_save: true, auto_save_delay: 1 }), { files: [own], keys: 'ctrl-end type:x wait:later', steps: { later: () => sleep(2500) } })
    same('file', fs.readFileSync(own, 'latin1'), body)
    same('dirty', shown(state).dirty, true)
    same('told', state.message !== '', true)
  },
  async 'autosave-character'(folder, same) {
    const body = Buffer.from('Relat\u00f3rio de manuten\u00e7\u00e3o\r\nConclu\u00edda n\u00e3o\r\n', 'latin1')
    const own = file(folder, 'a.md', body)
    const state = await run(settings(folder, { auto_save: true, auto_save_delay: 1 }), { files: [own], keys: 'ctrl-end type:\u6f22 wait:later', steps: { later: () => sleep(2500) } })
    same('file kept', fs.readFileSync(own).equals(body), true)
    same('told', state.message !== '', true)
  },
  // What Windows keeps beside the text of a file: another stream, attributes and the date of creation.
  async 'save-keeps-file'(folder, same) {
    const own = file(folder, 'a.md', 'text\n')
    fs.writeFileSync(`${own}:note`, 'stream')
    execFileSync('attrib', ['+h', own])
    const born = fs.statSync(own).birthtimeMs
    await sleep(1200)
    await run(settings(folder), { files: [own], keys: 'ctrl-end type:x ctrl-s' })
    same('text', fs.readFileSync(own, 'utf8').includes('x\n') || fs.readFileSync(own, 'utf8').endsWith('x'), true)
    same('stream', fs.existsSync(`${own}:note`) && fs.readFileSync(`${own}:note`, 'utf8'), 'stream')
    same('hidden', / H /.test(execFileSync('attrib', [own]).toString()), true)
    same('created', Math.abs(fs.statSync(own).birthtimeMs - born) < 5, true)
    same('left over', fs.readdirSync(folder).sort(), ['a.md', 'profile'])
  },
  async 'save-through-link'(folder, same) {
    const own = file(folder, 'real.md', 'text\n')
    const link = path.join(folder, 'link.md')
    try { fs.symlinkSync(own, link, 'file') } catch { return console.log('   (this account cannot create links: not tried)') }
    await run(settings(folder), { files: [link], keys: 'ctrl-end type:x ctrl-s' })
    same('still a link', fs.lstatSync(link).isSymbolicLink(), true)
    same('target', fs.readFileSync(own, 'utf8').includes('x'), true)
  },
  async 'save-read-only'(folder, same) {
    const own = file(folder, 'a.md', 'text\n')
    fs.chmodSync(own, 0o444)
    const state = await run(settings(folder), { files: [own], keys: 'ctrl-end type:x ctrl-s wait:asked', steps: { asked: (_, app) => app.ask('answer 1', 'answer') } })
    same('file', fs.readFileSync(own, 'utf8'), 'text\n')
    same('dirty', shown(state).dirty, true)
    fs.chmodSync(own, 0o666)
  },
  // The text from before is one undo away in both editors.
  async 'reload-undo-source'(folder, same) {
    const own = file(folder, 'a.txt', 'before\n')
    const state = await run(settings(folder), { files: [own], keys: 'wait:write ctrl-z', steps: { async write() { fs.writeFileSync(own, 'after\n'); await sleep(1500) } } })
    same('text', shown(state).text, 'before\n')
  },
  async 'reload-undo-visual'(folder, same) {
    const own = file(folder, 'a.md', 'before\n')
    const state = await run(settings(folder), { files: [own], keys: 'wait:write ctrl-z', steps: { async write() { fs.writeFileSync(own, 'after\n'); await sleep(1500) } } })
    same('text', shown(state).text, 'before\n')
  },
  // The column of the caret can fall inside an accented letter of the next row.
  async 'table-accents'(folder, same) {
    const own = file(folder, 'a.md', '| abc | b |\n| --- | --- |\n| ação | c |\n')
    const state = await run(settings(folder), { files: [own], keys: 'ctrl-home right right down type:x' })
    same('text', shown(state).text, '| abc | b |\n| --- | --- |\n| axção | c |\n')
  },
  // A document given up at the end does not come back.
  async 'given-up'(folder, same) {
    const own = file(folder, 'a.md', 'text\n')
    const profile = settings(folder)
    const app = launch([RUST_EXE, '--profile', profile, own, '--drive', path.join(profile, 'first.json'), '--keys', 'ctrl-end type:x ctrl-q'])
    await sleep(4000)
    same('question', (await app.ask('answer 2', 'answer')).done, true)
    await sleep(1500)
    await app.ask('kill', 'killed')
    const state = await run(profile, { keys: '', report: 'again' })
    same('tabs', state.tabs.map(({ name, dirty, text }) => ({ name, dirty, text })), [{ name: 'a.md', dirty: false, text: 'text\n' }])
  },
})
