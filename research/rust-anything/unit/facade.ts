// The original code is unchanged; this only gives it values that can be recorded.
import { analyzeLog, filterLog, findLevel, findTimestamp } from './logAnalysis.ts'

export interface Span { start: number, end: number }
export interface LevelSpan { start: number, end: number, level: number }
export interface Analysis { head: number[], level: number[], counts: number[] }
export interface View { visible: number[], occurrences: number[] }

export function timestamp(line: string): Span | null {
  return findTimestamp(line)
}

export function level(line: string): LevelSpan | null {
  const found = findLevel(line)
  return found && { start: found.start, end: found.end, level: found.level }
}

export async function analyze(text: string): Promise<Analysis> {
  const { head, level, counts } = (await analyzeLog(text, { slice: Infinity }))!
  return { head: [...head], level: [...level], counts }
}

export async function filter(text: string, levels: number[], query: string): Promise<View> {
  return filterLog((await analyzeLog(text, { slice: Infinity }))!, new Set(levels), query)
}
