/** Where an app of this computer is, as a person writes it. */
export type AppAddress = { port: number; path: string }

/** `5173`, `:5173/pay` or `http://localhost:5173/pay`. Only this computer: another host is no app of it. */
export function readAddress(written: string): AppAddress | undefined {
  const rest = written.trim().replace(/^https?:\/\//i, '')
  const found = /^(?:(?:localhost|127\.0\.0\.1|\[::1\]):|:)?(\d{1,5})(\/.*)?$/i.exec(rest)
  const port = Number(found?.[1])
  return port > 0 && port < 65536 ? { port, path: found?.[2] ?? '/' } : undefined
}

export const writeAddress = ({ port, path }: AppAddress): string => `localhost:${port}${path === '/' ? '' : path}`
