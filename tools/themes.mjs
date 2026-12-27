// node themes.mjs <Markdown Core 1.3.0 checkout>: converts its official CSS themes to the native format in
// assets/themes.json, and copies its English, Brazilian Portuguese and Spanish texts to assets/locales. Nothing is written in the checkout.
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from './paths.mjs'

const source = path.resolve(process.argv[2])
const desktop = path.join(source, 'packages/desktop')
const css = (...parts) => fs.readFileSync(path.join(source, 'packages', ...parts), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')
const themes = path.join('desktop/src/renderer/src/assets/themes')
const DARK = [...css('desktop/src/common/theme.ts').matchAll(/(?:railscasts|oneDark)Themes[^=]*= Object\.freeze\(\[([^\]]*)\]/g)]
  .flatMap((match) => [...match[1].matchAll(/'([^']+)'/g)].map((id) => id[1]))

const variables = (text) => Object.fromEntries([...text.matchAll(/^\s*--([\w-]+):\s*([^;]+);/gm)].map((m) => [m[1], m[2].trim()]))
const BASE = variables(css('desktop/src/renderer/src/assets/styles/index.css').match(/:root\s*\{[\s\S]*?\n\}/)[0])
const NAMED = { white: '#ffffff', black: '#000000', transparent: '#00000000', slategray: '#708090' }

const resolve = (value, all) => {
  for (let i = 0; i < 9 && value?.includes('var('); i++) {
    value = value.replace(/var\(--([\w-]+)(?:,\s*([^()]*(?:\([^)]*\))?[^()]*))?\)/, (_, name, other) => all[name] ?? other ?? '')
  }
  return value
}
/** #rrggbbaa */
const color = (value) => {
  // A gradient becomes its first color.
  value = value?.match(/^linear-gradient\((#[0-9a-f]+)/i)?.[1] ?? value
  value = NAMED[value] ?? value
  let hex = value?.match(/^#([0-9a-f]{3,8})$/i)?.[1]
  if (hex) {
    if (hex.length < 6) hex = [...hex].map((c) => c + c).join('')
    return `#${hex.padEnd(8, 'f')}`.toLowerCase()
  }
  const part = value?.match(/^rgba?\(([^)]+)\)$/)?.[1].split(/[\s,/]+/).filter(Boolean)
  if (!part) throw new Error(`Not a color: ${value}`)
  const byte = (n) => Math.round(Number(n)).toString(16).padStart(2, '0')
  const alpha = part[3]?.endsWith('%') ? parseFloat(part[3]) / 100 : Number(part[3] ?? 1)
  return `#${byte(part[0])}${byte(part[1])}${byte(part[2])}${byte(alpha * 255)}`
}

const UI = {
  accent: 'themeColor', text: 'editorColor', strong_text: 'editorColor80', muted: 'editorColor60', faint: 'editorColor30',
  line: 'editorColor10', background: 'editorBgColor', icon: 'iconColor', selection: 'selectionColor', match: 'highlightColor',
  sidebar: 'sideBarBgColor', sidebar_text: 'sideBarColor', sidebar_title: 'sideBarTitleColor', hover: 'sideBarItemHoverBgColor',
  float: 'floatBgColor', float_text: 'floatFontColor', primary: 'buttonPrimaryBgColor', primary_text: 'buttonPrimaryFontColor'
}
const DOCUMENT = {
  background: 'editorBgColor', text: 'editorColor', muted: 'editorColor50', faint: 'editorColor30', line: 'editorColor10',
  selection: 'selectionColor', match: 'highlightColor', h1: 'h1Color', h2: 'h2Color', h3: 'h3Color', h4: 'h4Color', h5: 'h5Color',
  h6: 'h6Color', strong: 'strongColor', emphasis: 'emColor', link: 'linkColor', quote: 'blockquoteTextColor',
  quote_bar: 'blockquoteBorderColor', rule: 'hrColor', marker: 'listMarkerColor', table: 'tableBorderColor', code: 'codeBgColor'
}
const pick = (names, all) => Object.fromEntries(Object.entries(names).map(([key, name]) => [key, color(resolve(all[name], all))]))

// The token class of Prism that each kind of token of the native highlighter takes its color from.
const TOKENS = {
  comment: 'comment', keyword: 'keyword', string: 'string', number: 'number', function: 'function', type: 'class-name',
  tag: 'tag', property: 'property', attribute: 'attr-name', operator: 'operator', punctuation: 'punctuation',
  variable: 'variable', constant: 'constant'
}
const LIGHT_CODE = css('muya/src/assets/styles/prismjs/light.theme.css')
const code = (text, all) => {
  const found = {}
  for (const [, selectors, body] of text.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const value = body.match(/(?:^|[\s;])color:\s*([^;!]+)/)?.[1].trim()
    if (!value) continue
    for (const selector of selectors.split(',')) {
      const name = selector.trim().match(/^\.token\.([\w-]+)$/)?.[1]
      if (name) found[name] = value
    }
  }
  const kinds = Object.entries(TOKENS).filter(([, name]) => found[name]).map(([key, name]) => [key, color(resolve(found[name], all))])
  return { background: color(resolve(all.codeBlockBgColor, all)), text: color(resolve(all.codeBlockColor, all)), ...Object.fromEntries(kinds) }
}

const imported = (text) => [...text.matchAll(/@import\s+['"]([^'"]+)['"]/g)].map((m) => m[1])
const label = (id) => id.split('-').map((word) => word[0].toUpperCase() + word.slice(1)).join(' ')
const list = []
const names = fs.readdirSync(path.join(source, 'packages', themes)).filter((name) => name.endsWith('.css')).map((name) => name.replace('.theme.css', ''))
for (const id of ['light', ...names]) {
  const text = id === 'light' ? '' : css(themes, `${id}.theme.css`)
  const prism = path.join(themes, 'prismjs', `${id}.theme.css`)
  const own = fs.existsSync(path.join(source, 'packages', prism)) ? css(prism) : ''
  const all = { ...BASE, ...variables(own), ...variables(text) }
  const tokens = [LIGHT_CODE, DARK.includes(id) ? css(themes, 'prismjs/dark.theme.css') : '', own, text].join('\n')
  if (imported(text).length) console.log(id, 'imports', imported(text).join(' '))
  list.push({ id, name: label(id), dark: DARK.includes(id), ui: pick(UI, all), document: pick(DOCUMENT, all), code: code(tokens, all) })
}
for (const id of ['markdown-core-light', 'markdown-core-dark']) {
  const text = css(themes, 'prismjs', `${id}.theme.css`)
  list.push({ id, name: label(id), dark: id.endsWith('dark'), code: code(text, { ...BASE, ...variables(text) }) })
}
list.sort((a, b) => a.dark - b.dark || a.id.localeCompare(b.id))
fs.writeFileSync(path.join(ROOT, 'assets/themes.json'), `${JSON.stringify(list, null, 1)}\n`)
for (const language of ['en', 'pt', 'es']) {
  fs.copyFileSync(path.join(desktop, 'static/locales', `${language}.json`), path.join(ROOT, 'assets/locales', `${language}.json`))
}
console.log(list.length, 'themes,', list.filter((theme) => theme.dark).length, 'dark')
