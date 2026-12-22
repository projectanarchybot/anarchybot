/** What each browser chooses for itself. `public/theme.js` reads it before the first paint. */
import { remembered } from './storage'

export type Theme = 'light' | 'dark' | 'system'
export type Language = 'pt' | 'en'

declare global {
  interface Window {
    /** From `public/theme.js`. */
    showTheme(theme: Theme): void
    language: Language
  }
}

export const THEME_KEY = 'theme'
const LANGUAGE_KEY = 'language'

export function readTheme(): Theme {
  const kept = remembered.read(THEME_KEY)
  return kept === 'light' || kept === 'dark' ? kept : 'system'
}

export function chooseTheme(theme: Theme): void {
  remembered.write(THEME_KEY, theme === 'system' ? undefined : theme)
  window.showTheme(theme)
}

/** The words are read once, so a change of language opens the page again. */
export function chooseLanguage(language: Language): void {
  remembered.write(LANGUAGE_KEY, language)
  location.reload()
}
