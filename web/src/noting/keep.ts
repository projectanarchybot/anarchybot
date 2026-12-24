/**
 * Where the pieces wait on this device until the server heard them: in the database of the browser,
 * which keeps them while the page is closed. Where there is none, in memory while the page is open.
 */
export type Piece = { id: string; number: number; sound: Blob }

export type Kept = {
  put: (piece: Piece) => Promise<void>
  /** The oldest of those of one meeting. */
  next: (id: string) => Promise<Piece | undefined>
  drop: (id: string, number: number) => Promise<void>
  /** Erases all the sound there is. */
  clear: () => Promise<void>
}

export function inMemory(): Kept {
  let pieces: Piece[] = []
  return {
    put: async (piece) => void pieces.push(piece),
    next: async (id) => pieces.find((one) => one.id === id),
    drop: async (id, number) => void (pieces = pieces.filter((one) => one.id !== id || one.number !== number)),
    clear: async () => void (pieces = []),
  }
}

const NAME = 'noting'

const done = <T>(request: IDBRequest<T>): Promise<T> =>
  new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })

export async function onDevice(): Promise<Kept> {
  try {
    const opening = indexedDB.open(NAME, 1)
    opening.onupgradeneeded = () => opening.result.createObjectStore(NAME, { keyPath: ['id', 'number'] })
    const database = await done(opening)
    const pieces = (mode: IDBTransactionMode) => database.transaction(NAME, mode).objectStore(NAME)
    return {
      put: async (piece) => void (await done(pieces('readwrite').put(piece))),
      // The key is the meeting and the number, in this order, and an array sorts after any number.
      next: (id) => done<Piece | undefined>(pieces('readonly').get(IDBKeyRange.bound([id], [id, []]))),
      drop: async (id, number) => void (await done(pieces('readwrite').delete([id, number]))),
      clear: async () => void (await done(pieces('readwrite').clear())),
    }
  } catch {
    return inMemory()
  }
}
