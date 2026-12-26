import { readFileSync } from 'node:fs'

// Read by the build of the extension, by its test and by what the apps are made from. Apart from
// `version.ts`: what builds the screen alone, as the container does, has not the server beside it.

// The domain of the service of accounts, written once, in the server.
const anywhere = readFileSync(new URL('../crates/server/src/anywhere/mod.rs', import.meta.url), 'utf8')
const domain = /^const DOMAIN: &str = "([^"]+)";$/m.exec(anywhere)?.[1]
if (domain === undefined) throw new Error('the server says nothing of a domain')

export const SERVICE_DOMAIN = domain
export const SERVICE_SITE = `https://${domain}/`
