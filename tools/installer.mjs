// node installer.mjs <makensis.exe>: what `installer/setup.nsi` does with shortcuts and with a program that is open.
// Setup itself never runs here: its own lines about shortcuts and about removing the program are taken out of the script and
// compiled alone, with folders of the test in place of the Desktop, the Start menu and the installation. Nothing reads
// or writes the registry. Setup as a whole still needs a virtual machine: see docs/WINDOWS-PACKAGE.md.
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { launch } from './launch.mjs'
import { RESULTS, ROOT, RUST_EXE } from './paths.mjs'

const makensis = process.argv[2]
const folder = path.join(RESULTS, `installer-${process.pid}`)
fs.mkdirSync(folder, { recursive: true })

const setup = fs.readFileSync(path.join(ROOT, 'installer/setup.nsi'), 'utf8').replaceAll('\r\n', '\n')
const part = (from, to) => {
  const at = setup.indexOf(from)
  const end = setup.indexOf(to, at)
  if (at < 0 || end < 0) throw new Error(`setup.nsi has no "${from}" before "${to}"`)
  return setup.slice(at, end)
}
const script = `Unicode true
!include "LogicLib.nsh"
!include "FileFunc.nsh"
Name "Markdown Rust shortcut test"
OutFile "${path.join(folder, 'part.exe')}"
RequestExecutionLevel user
SilentInstall silent
!macro Told TEXT
    FileOpen $9 "$EXEDIR\\told.txt" a
    FileSeek $9 0 END
    FileWrite $9 "\${TEXT} "
    FileClose $9
!macroend
${part('!macro ShortcutState', 'Function .onInit')}
${part('Function CreateDesktopShortcut', 'Function ShowDefaultApps')}
Section
    \${GetParameters} $8
    StrCmp $8 "remove" removing
    SetOutPath "$INSTDIR"
${part('    !insertmacro CreateOwnShortcut "$SMPROGRAMS', '    ${If} $Selection')}
    StrCmp $8 "desktop" 0 done
    Call CreateDesktopShortcut
    Goto done
files_failed:
    SetErrorLevel 3
    Goto done
removing:
${part('    IfFileExists "$INSTDIR\\MarkdownRust.exe" 0 remove\n', '    !insertmacro ForgetType')}
done:
SectionEnd
`.replace(/MessageBox \S+ "([^"]*)" \/SD IDOK/g, (_, text) => `!insertmacro Told "${text.replace(/\$\((\w+)\)/, '$1')}"`)
  .replaceAll('"$(DesktopConflict)"', '"DesktopConflict"').replaceAll('"$(StartMenuConflict)"', '"StartMenuConflict"')
  .replaceAll('$DESKTOP', '$EXEDIR\\Desktop').replaceAll('$SMPROGRAMS', '$EXEDIR\\Start').replaceAll('$INSTDIR', '$EXEDIR\\App')
if (/HKCU|HKLM|Reg|\$(DESKTOP|SMPROGRAMS|INSTDIR|LOCALAPPDATA|APPDATA|PROFILE)|ExecShell/.test(script)) throw new Error('The part taken out reaches something real')
fs.writeFileSync(path.join(folder, 'part.nsi'), `\ufeff${script}`)
// Ends as a program that broke would, instead of answering.
fs.writeFileSync(path.join(folder, 'broken.nsi'), `\ufeffUnicode true\nName "broken"\nOutFile "${path.join(folder, 'broken.exe')}"\nRequestExecutionLevel user\nSilentInstall silent\nSection\nSetErrorLevel 101\nSectionEnd\n`)
for (const name of ['part', 'broken']) execFileSync(makensis, ['/WX', '/V2', path.join(folder, `${name}.nsi`)], { stdio: 'inherit' })

const LINK = 'Markdown Rust.lnk'
const problems = []
const place = (name, program = RUST_EXE) => {
  const root = path.join(folder, name)
  for (const inner of ['App', 'Desktop', 'Start']) fs.mkdirSync(path.join(root, inner), { recursive: true })
  const exe = path.join(root, 'App/MarkdownRust.exe')
  fs.copyFileSync(program, exe)
  fs.copyFileSync(path.join(folder, 'part.exe'), path.join(root, 'part.exe'))
  const [desktop, start] = ['Desktop', 'Start'].map((inner) => path.join(root, inner, LINK))
  return {
    root, exe, desktop, start,
    run: (what = '') => spawnSync(path.join(root, 'part.exe'), what ? [what] : [], { timeout: 30000 }).status,
    told: () => { const file = path.join(root, 'told.txt'); const text = fs.existsSync(file) ? fs.readFileSync(file, 'utf8').trim() : ''; fs.rmSync(file, { force: true }); return text },
    has: () => [exe, desktop, start].map((file) => fs.existsSync(file)),
    same: (what, got, expected) => { const good = JSON.stringify(got) === JSON.stringify(expected); if (!good) problems.push(name); console.log(good ? 'ok' : 'FAILED', `${name}: ${what}`, good ? '' : `${JSON.stringify(got)} instead of ${JSON.stringify(expected)}`) },
  }
}
const owned = (link, exe) => spawnSync(exe, ['--shortcut-owned', link, exe]).status
/** Shortcuts as a person or another program makes them: `[file, target, arguments, hotkey]`. */
const links = (list) => {
  const text = list.map(([file, target, args = '', key = '']) => `$l=$s.CreateShortcut('${file}');$l.TargetPath='${target}';$l.Arguments='${args}';if('${key}'){$l.Hotkey='${key}'};$l.Description='made by the test';$l.Save()`).join(';')
  execFileSync('powershell.exe', ['-NoProfile', '-Command', `$s=New-Object -ComObject WScript.Shell;${text}`])
}

const fresh = place('fresh')
fresh.same('ends well', [fresh.run(), fresh.told()], [0, ''])
fresh.same('no desktop shortcut unless asked', fresh.has(), [true, false, true])
fresh.same('the option creates it', [fresh.run('desktop'), fresh.told(), owned(fresh.desktop, fresh.exe), owned(fresh.start, fresh.exe)], [0, '', 0, 0])
fresh.same('removal takes both', [fresh.run('remove'), fresh.told(), fresh.has()], [0, '', [false, false, false]])

const foreign = place('foreign')
const own = place('own')
const other = path.join(foreign.root, 'Other.exe')
fs.copyFileSync(path.join(folder, 'broken.exe'), other)
links([[foreign.desktop, other], [foreign.start, other], [own.desktop, own.exe, '--profile X', 'CTRL+ALT+M'], [own.start, own.exe]])
const bytes = (at) => [at.desktop, at.start].map((file) => (fs.existsSync(file) ? fs.readFileSync(file).toString('base64') : null))
let before = bytes(foreign)
foreign.same('Setup says so for both', [foreign.run('desktop'), foreign.told()], [0, 'StartMenuConflict DesktopConflict'])
foreign.same('and leaves them alone', bytes(foreign), before)
foreign.same('removal too', [foreign.run('remove'), foreign.told(), bytes(foreign), fs.existsSync(foreign.exe)], [0, '', before, false])
before = bytes(own)
own.same('another Setup keeps the options of the person', [own.run('desktop'), own.told(), bytes(own)], [0, '', before])
own.same('removal takes them', [own.run('remove'), own.has()], [0, [false, false, false]])

const damaged = place('damaged')
fs.writeFileSync(damaged.desktop, 'not a shortcut')
fs.mkdirSync(damaged.start)
damaged.same('is not ours', [damaged.run('desktop'), damaged.told()], [0, 'StartMenuConflict DesktopConflict'])
damaged.same('and stays', [damaged.run('remove'), fs.readFileSync(damaged.desktop, 'utf8'), fs.existsSync(damaged.start)], [0, 'not a shortcut', true])

const broken = place('broken-check', path.join(folder, 'broken.exe'))
links([[broken.desktop, other], [broken.start, other]])
before = bytes(broken)
broken.same('a check that ends badly protects the file', [broken.run('desktop'), broken.told(), bytes(broken)], [0, 'StartMenuConflict DesktopConflict', before])
broken.same('also in the removal', [broken.run('remove'), bytes(broken)], [0, before])

const open = place('open')
open.run('desktop')
const app = launch([open.exe, '--profile', path.join(open.root, 'profile')])
await app.next('visible')
open.same('removal refuses while the program is open', [open.run('remove'), open.told(), open.has()], [1, 'RemoveClose', [true, true, true]])
await app.ask('kill', 'killed')
open.same('and works after it closes', [open.run('remove'), open.told(), open.has(), fs.readdirSync(path.join(open.root, 'App'))], [0, '', [false, false, false], []])

for (const at of [fresh, foreign, own, damaged, broken, open]) fs.rmSync(path.join(at.root, 'App'), { recursive: true, force: true })
console.log(problems.length ? `${problems.length} problems, see ${folder}` : 'all as expected')
process.exit(problems.length ? 1 : 0)
