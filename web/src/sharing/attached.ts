/**
 * What the files of the skills of a file of bots hold. It is taken out before the file is sent to
 * be read, and sent apart once the person accepts.
 */
import { fromBase64 } from '../lib/base64'
import type { BotSource, SkillFile } from '../lib/protocol'

type FileData = { name: string; data?: unknown; id?: string }
type Knows = { skills?: { files?: FileData[] }[] }

/** One file of bots without what its attachments hold, and how to put them back as kept here. */
export type Slim = { source: BotSource; keep: (send: (file: File) => Promise<SkillFile>) => Promise<BotSource> }

export function slim(source: BotSource): Slim {
  const same: Slim = { source, keep: async () => source }
  if (!source.path.toLowerCase().endsWith('.json')) return same
  let read: Knows & { bots?: Knows[] }
  let carried: { entry: FileData; data: string }[]
  try {
    read = JSON.parse(source.text.replace(/^\uFEFF/, ''))
    carried = [read, ...(read.bots ?? [])].flatMap((one) =>
      (one.skills ?? []).flatMap((skill) =>
        (skill.files ?? []).flatMap((entry) => {
          const { data } = entry
          // Which file kept here it is, only this screen says.
          delete entry.id
          delete entry.data
          return typeof data === 'string' ? [{ entry, data }] : []
        }),
      ),
    )
  } catch {
    // Not one of ours: the server says so.
    return same
  }
  if (carried.length === 0) return same
  const written = () => ({ path: source.path, text: JSON.stringify(read) })
  return {
    source: written(),
    async keep(send) {
      for (const { entry, data } of carried) entry.id = (await send(new File([fromBase64(data)], entry.name))).id
      return written()
    },
  }
}
