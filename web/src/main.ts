import './app.css'
import 'virtual:opening.css'
import { speak } from './lib/texts'

// One after the other, but already on their way: `public/theme.js` and the build ask for both at once.
const words = { pt: () => import('./lib/words/pt'), en: () => import('./lib/words/en'), es: () => import('./lib/words/es') }[window.language]()
speak((await words).default)
const { start } = await import('./start')
await start()
