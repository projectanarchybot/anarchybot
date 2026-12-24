import { readFileSync } from 'node:fs'

// The number of the release, written once, in the workspace of Cargo.
const cargo = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8')
const found = /^version = "(\d+\.\d+\.\d+)"/m.exec(cargo)?.[1]
if (found === undefined) throw new Error('Cargo.toml says no version')

export const VERSION = found
