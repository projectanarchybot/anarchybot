import type { Page } from '@playwright/test'

/** Everything the page complains about from now on. */
export function problemsOf(page: Page): string[] {
  const problems: string[] = []
  page.on('console', (one) => one.type() === 'error' && problems.push(one.text()))
  page.on('pageerror', (error) => problems.push(error.message))
  return problems
}
