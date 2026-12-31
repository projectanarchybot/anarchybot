// The page uses it too, when the person chooses.
window.showTheme = (theme) => {
  const root = document.documentElement
  const forced = theme === 'light' || theme === 'dark'
  if (forced) root.dataset.theme = theme
  else delete root.dataset.theme
  // The bar of the browser follows the theme of the page, not the one of the system.
  for (const color of document.querySelectorAll('meta[name="theme-color"]')) {
    const { scheme } = color.dataset
    color.media = forced ? (scheme === theme ? 'all' : 'not all') : `(prefers-color-scheme: ${scheme})`
  }
}

window.showLetters = (letters) => {
  const root = document.documentElement
  if (letters === 'large' || letters === 'larger') root.dataset.letters = letters
  else delete root.dataset.letters
}

// What the menu is painted with, over the background the person chose: the page uses it as the
// scene comes, and it is kept so that the next opening has the colour from the first paint.
window.showBackdrop = (look) => {
  const root = document.documentElement
  root.dataset.menu = look.tone
  root.dataset.way = look.way
  for (const name of ['color', 'end', 'ink']) {
    if (look[name]) root.style.setProperty(`--backdrop-${name}`, look[name])
    else root.style.removeProperty(`--backdrop-${name}`)
  }
  try {
    localStorage.setItem('backdrop', JSON.stringify(look))
  } catch {
    // A browser that keeps nothing starts with the colour of the start every time.
  }
}

/** A browser that keeps nothing follows the system. */
const chosen = (key) => {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

// Before the first paint, so that a chosen theme never flashes the other one.
window.showTheme(chosen('theme'))
window.showLetters(chosen('letters'))
try {
  const backdrop = JSON.parse(chosen('backdrop'))
  if (backdrop) window.showBackdrop(backdrop)
} catch {
  // What was kept cannot be read: the scene says it again when it comes.
}

// The same three as `tongueOf`, which this file, running alone, cannot import.
const tag = chosen('language') ?? navigator.language ?? 'pt'
window.language = tag.startsWith('pt') ? 'pt' : tag.startsWith('es') ? 'es' : 'en'
// The logo opens the app once in a tab: a page loaded again in it just appears.
if (document.currentScript.dataset.opening !== undefined) {
  try {
    if (sessionStorage.getItem('opened')) document.documentElement.dataset.opened = ''
    sessionStorage.setItem('opened', '1')
  } catch {
    // A browser that keeps nothing opens every time.
  }
}

// The build says where the words of each language are. Asked for now, they come along with the program.
const words = document.currentScript.dataset[window.language]
if (words) {
  const link = document.createElement('link')
  link.rel = 'modulepreload'
  link.crossOrigin = ''
  link.href = words
  document.head.append(link)
}
