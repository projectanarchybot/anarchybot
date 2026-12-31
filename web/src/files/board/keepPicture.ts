// Sends a picture made on this device for a board. It is here, and not with the connection, so
// that it comes only with the board.
import type { App } from '../../lib/app.svelte'
import { Refusal } from '../../lib/protocol'
import { refusalOf } from '../../lib/server'

/** Keeps it where whoever sees the board sees it: in its conversation, or with the documents. */
export async function keepPicture(app: App, picture: File, conversationId?: string): Promise<string> {
  if (!conversationId) return (await app.keepFile(picture)).id
  const response = await fetch(`/files?${new URLSearchParams({ conversation: conversationId, name: picture.name })}`, { method: 'POST', body: picture })
  if (!response.ok) throw new Refusal(refusalOf(response.status), 'not kept')
  return ((await response.json()) as { id: string }).id
}
