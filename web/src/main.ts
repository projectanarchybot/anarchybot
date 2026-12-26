import './app.css'
import 'virtual:opening.css'
import { firstWords, speak } from './lib/texts'

// One after the other, but already on their way: `public/theme.js` and the build ask for both at once.
speak((await firstWords()).default)
const { start } = await import('./start')
await start()
