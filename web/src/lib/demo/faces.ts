/** How the made-up people are drawn, and what the one who looks writes about themselves. */
import { fromBase64 } from '../base64'
import type { Face, InitialColor, Question, Workspace } from '../protocol'

export class DemoFaces {
  #mine: { name?: string; color?: InitialColor; photo?: number } = {}
  /** Where the photo is shown from. */
  address = ''

  /** The workspace with how each one is drawn. Alone, the name is the one the bots already use. */
  told(workspace: Workspace): Workspace {
    const me = workspace.me?.id ?? 'owner'
    const called = workspace.modes?.find((one) => one.personId === me)?.callsMe
    const people = workspace.people ?? [{ id: me, name: called ?? '' }]
    const faces: Face[] = people.map((one) => (one.id === me ? { ...one, ...this.#mine } : one))
    return { ...workspace, faces }
  }

  write({ name, color, photo, dropPhoto }: Extract<Question, { type: 'setMe' }>): void {
    this.#mine = { name, color, photo: dropPhoto ? undefined : this.#mine.photo }
    if (photo === undefined) return
    this.address = URL.createObjectURL(new Blob([fromBase64(photo)]))
    this.#mine.photo = Date.now()
  }
}
