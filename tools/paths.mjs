// The fixtures and the published 1.3.0 are read from the folder prepared by the Markdown Core audit.
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
export const BENCH = process.env.MC_POC_BENCH ?? path.join(os.tmpdir(), 'mc-poc-bench')
export const FIXTURES = path.join(BENCH, 'fixtures')
export const PROFILES = path.join(BENCH, 'profiles')
export const RESULTS = path.join(ROOT, 'results')
export const ELECTRON_EXE = path.join(BENCH, 'electron-1.3.0/MarkdownCore.exe')
export const RUST_EXE = path.resolve(process.env.MR_EXE ?? path.join(ROOT, 'target/release/markdown-rust.exe'))
export const PROBE = path.join(ROOT, 'target/probe/release/probe.exe')
