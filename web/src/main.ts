import './app.css'
import 'virtual:opening.css'
import { speak } from './lib/texts'

// One after the other, but already on their way: `public/theme.js` and the build ask for both at once.
const words = window.language === 'pt' ? import('./lib/words/pt') : import('./lib/words/en')
speak((await words).default)
const { start } = await import('./start')
await start()
