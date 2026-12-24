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

window.language = (chosen('language') ?? navigator.language ?? 'pt').startsWith('pt') ? 'pt' : 'en'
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
