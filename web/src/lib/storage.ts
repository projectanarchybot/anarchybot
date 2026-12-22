/** What the browser keeps between visits. One that keeps nothing still shows the page: it only forgets the choices. */
export const remembered = {
  read(key: string): string | undefined {
    try {
      return globalThis.localStorage?.getItem(key) ?? undefined
    } catch {
      return undefined
    }
  },
  /** Without a value, forgets. */
  write(key: string, value?: string): void {
    try {
      if (value === undefined) globalThis.localStorage?.removeItem(key)
      else globalThis.localStorage?.setItem(key, value)
    } catch {
      // Full or forbidden: the choice then lasts while the tab does.
    }
  },
}
