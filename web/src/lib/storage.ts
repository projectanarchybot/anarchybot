/** What the browser keeps. One that keeps nothing still shows the page: it only forgets the choices. */
const keptIn = (storage: () => Storage | undefined) => ({
  read(key: string): string | undefined {
    try {
      return storage()?.getItem(key) ?? undefined
    } catch {
      return undefined
    }
  },
  /** Without a value, forgets. */
  write(key: string, value?: string): void {
    try {
      if (value === undefined) storage()?.removeItem(key)
      else storage()?.setItem(key, value)
    } catch {
      // Full or forbidden: the choice then lasts while the tab does.
    }
  },
})

/** Between visits. */
export const remembered = keptIn(() => globalThis.localStorage)
/** While the tab lives, also when it is loaded again. */
export const ofTheTab = keptIn(() => globalThis.sessionStorage)
