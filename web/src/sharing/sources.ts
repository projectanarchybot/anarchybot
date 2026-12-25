/** The files the person chose, read on their device before anything is sent. */
import type { BotSource, FileProblem } from '../lib/protocol'
import { slim } from './attached'

/** As the server holds them to, once what the attachments of skills hold is out. */
const LARGEST = 400_000
/** With the attachments in: what one file of bots may carry of them, written as text. */
const LARGEST_WHOLE = 42_000_000
const MOST = 100

/** Only texts of the formats that are read, out of what a folder of another program has. */
const READ = /\.(json|md)$/i
const NOT_THEIRS = /(^|\/)(node_modules|\.git)\//

export async function sourcesOf(chosen: Iterable<File>): Promise<BotSource[] | FileProblem> {
  const files = [...chosen].filter((file) => READ.test(file.name) && !NOT_THEIRS.test(file.webkitRelativePath))
  if (files.length === 0) return 'notOurs'
  if (files.length > MOST) return 'tooMany'
  if (files.reduce((bytes, file) => bytes + file.size, 0) > LARGEST_WHOLE) return 'tooBig'
  const sources = await Promise.all(files.map(async (file) => ({ path: file.webkitRelativePath || file.name, text: await file.text() })))
  const read = sources.reduce((bytes, source) => bytes + new Blob([slim(source).source.text]).size, 0)
  return read > LARGEST ? 'tooBig' : sources
}

/** How many notes a text of memory lists. */
export const notesIn = (memories: string): number => memories.split('\n').filter((line) => /^\s*([-*•]|\d+[.)])\s+\S/.test(line)).length
