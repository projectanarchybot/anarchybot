/** What each browser chooses for itself. `public/theme.js` reads it before the first paint. */
import type { Appearance, BackgroundWay, Look } from './protocol'
import { remembered } from './storage'

export type Theme = Look['theme']
export type Language = 'pt' | 'en' | 'es'
export type Letters = Look['letters']

declare global {
  interface Window {
    /** From `public/theme.js`. */
    showTheme(theme: Theme): void
    showLetters(letters: Letters): void
    showBackdrop(look: { tone: 'dark' | 'light' | 'plain'; way: BackgroundWay; color?: string; end?: string; ink?: string }): void
    language: Language
  }
}

export const THEME_KEY = 'theme'
const LANGUAGE_KEY = 'language'
const LETTERS_KEY = 'letters'
/** Told how this browser looks whenever that changes. */
const watchers = new Set<(look: Look) => void>()

export const readLetters = (): Letters => {
  const kept = remembered.read(LETTERS_KEY)
  return kept === 'large' || kept === 'larger' ? kept : 'normal'
}

const look = (): Look => ({ theme: readTheme(), language: window.language, letters: readLetters() })

/** Tells the look at once, and again on each change, until the function returned is called. */
export function watchLook(watcher: (look: Look) => void): () => void {
  watchers.add(watcher)
  watcher(look())
  return () => void watchers.delete(watcher)
}

const changed = (): void => watchers.forEach((watcher) => watcher(look()))

/** What a bot was asked to change from this browser. */
export function wear({ setting, value }: Appearance): void {
  if (setting === 'theme') chooseTheme(value as Theme)
  else if (setting === 'language') chooseLanguage(value as Language)
  else {
    remembered.write(LETTERS_KEY, value === 'normal' ? undefined : value)
    window.showLetters(value as Letters)
    changed()
  }
}

export function readTheme(): Theme {
  const kept = remembered.read(THEME_KEY)
  return kept === 'light' || kept === 'dark' ? kept : 'system'
}

export function chooseTheme(theme: Theme): void {
  remembered.write(THEME_KEY, theme === 'system' ? undefined : theme)
  window.showTheme(theme)
  changed()
}

/** The words are read once, so a change of language opens the page again. */
export function chooseLanguage(language: Language): void {
  remembered.write(LANGUAGE_KEY, language)
  location.reload()
}
