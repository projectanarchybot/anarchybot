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

// Before the first paint, so that a chosen theme never flashes the other one.
try {
  window.showTheme(localStorage.getItem('theme'))
} catch {
  // A browser that keeps nothing follows the system.
}
