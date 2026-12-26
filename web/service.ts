import { readFileSync } from 'node:fs'

// Read only by the build of the extension, apart from `version.ts`: what builds the screen alone, as
// the container does, has not the server beside it.

// The domain of the service of accounts, written once, in the server. None until there is one.
const anywhere = readFileSync(new URL('../crates/server/src/anywhere/mod.rs', import.meta.url), 'utf8')
const domain = /^const DOMAIN: Option<&str> = (?:None|Some\("([^"]+)"\));$/m.exec(anywhere)
if (domain === null) throw new Error('the server says nothing of a domain')

export const SERVICE_SITE = domain[1] === undefined ? undefined : `https://${domain[1]}/`
