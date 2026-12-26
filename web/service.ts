import { readFileSync } from 'node:fs'

// Read only by the build of the extension and by its test, apart from `version.ts`: what builds the
// screen alone, as the container does, has not the server beside it.

// The domain of the service of accounts, written once, in the server.
const anywhere = readFileSync(new URL('../crates/server/src/anywhere/mod.rs', import.meta.url), 'utf8')
const domain = /^const DOMAIN: &str = "([^"]+)";$/m.exec(anywhere)
if (domain === null) throw new Error('the server says nothing of a domain')

export const SERVICE_SITE = `https://${domain[1]}/`
