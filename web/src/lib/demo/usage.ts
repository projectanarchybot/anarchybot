/** What the made-up team spent: this month as drawn, the ones before with a deleted agent. */
import type { MonthUsage, MyYear, SourceUsage } from '../protocol'

/** How tall each day was in the drawing, repeated for as long as needed. */
const PACE = [2.2, 4.9, 6.5, 1.6, 0, 6, 4.3, 4.3, 7.6, 7, 1.1, 0.5, 7.6, 7.6, 6.5, 4.9, 8.1, 2.2, 0, 6, 4.9, 6]

/** `spent` shared by the first `known` days of a month that has `length`. */
function days(length: number, known: number, spent: number): number[] {
  const weights = Array.from({ length }, (_, day) => (day < known ? (PACE[day % PACE.length] ?? 0) : 0))
  const all = weights.reduce((sum, one) => sum + one, 0)
  return weights.map((one) => (all > 0 ? (one / all) * spent : 0))
}

const worked = (agentId: string, turns: number, minutes: number, spentUsd: number, limitUsd?: number) => ({
  agentId,
  turns,
  tookMs: minutes * 60_000,
  spentUsd,
  limitUsd,
})

const from = (source: SourceUsage['source'], turns: number, spentUsd: number) => ({ source, turns, spentUsd })

/** A year with something almost every week, of the bots of the demo, up to the day it is. */
export function yearOf(now: Date): MyYear {
  const year = now.getFullYear()
  const length = new Date(year, 1, 29).getMonth() === 1 ? 366 : 365
  const today = Math.floor((Date.UTC(year, now.getMonth(), now.getDate()) - Date.UTC(year, 0, 1)) / 86_400_000)
  const asked = (agentId: string, requests: number, spentUsd: number) => ({ agentId, requests, spentUsd })
  return {
    year,
    days: Array.from({ length }, (_, day) => (day > today ? 0 : day === today ? 3 : (day * 5) % 11)),
    streak: 12,
    ever: true,
    bots: [asked('nina', 61, 8.9), asked('tobias', 37, 5.4), asked('ivo', 29, 4.3)],
  }
}

export function usageOf(month: string, now: Date): MonthUsage {
  const [year = 0, number = 1] = month.split('-').map(Number)
  const length = new Date(year, number, 0).getDate()
  if (year === now.getFullYear() && number === now.getMonth() + 1) {
    return {
      spentUsd: 18.4,
      limitUsd: 50,
      days: days(length, now.getDate(), 18.4),
      cachedShare: 0.82,
      agents: [
        worked('nina', 64, 192, 9.1, 10),
        worked('ivo', 41, 80, 4, 10),
        worked('dora', 23, 52, 3.2),
        worked('tobias', 18, 40, 2.1, 10),
      ],
      sources: [from('conversation', 98, 11.3), from('unattended', 31, 4.9), from('team', 17, 2.2)],
    }
  }
  const before = year < now.getFullYear() || number < now.getMonth() + 1
  return {
    spentUsd: before ? 12 : 0,
    estimated: before || undefined,
    limitUsd: 50,
    days: days(length, before ? length : 0, 12),
    agents: before
      ? [worked('nina', 30, 70, 7, 10), { ...worked('tobias', 9, 12, 3), estimated: true }, worked('gone', 4, 6, 2)]
      : [],
    sources: before ? [from('conversation', 43, 12)] : [],
  }
}
