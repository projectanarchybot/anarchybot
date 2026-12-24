import AxeBuilder from '@axe-core/playwright'
import { expect, type Page } from '@playwright/test'

/** Everything the page complains about from now on. */
export function problemsOf(page: Page): string[] {
  const problems: string[] = []
  page.on('console', (one) => one.type() === 'error' && problems.push(one.text()))
  page.on('pageerror', (error) => problems.push(error.message))
  return problems
}

/** Fails on what is wrong with the page as it stands: what a screen reader trips on, what overflows sideways and what it complained about, but for what was `expected`. */
export async function faultless(page: Page, problems: string[], expected?: RegExp): Promise<void> {
  const { violations } = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
  expect(violations.map((one) => `${one.id}: ${one.nodes.map((node) => `${node.html} ${node.failureSummary}`).join('\n')}`)).toEqual([])
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 'nothing overflows sideways').toBeLessThanOrEqual(0)
  expect(problems.filter((problem) => !expected?.test(problem))).toEqual([])
}
