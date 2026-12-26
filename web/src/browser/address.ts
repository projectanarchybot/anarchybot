/** An address as it is shown, without what every one begins with. */
export const bare = (url: string): string => url.replace(/^https?:\/\//, '').replace(/\/$/, '')

/** The address read, or nothing of what is none. Not `URL.canParse`, which older webviews of phones lack. */
export function urlOf(address: string): URL | undefined {
  try {
    return new URL(address)
  } catch {
    return undefined
  }
}

/** The site of an address, or none of what is no address of the web. */
export function siteOf(url: string): string {
  const found = urlOf(url)
  return found && (found.protocol === 'http:' || found.protocol === 'https:') ? found.host : ''
}
