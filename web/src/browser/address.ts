/** An address as it is shown, without what every one begins with. */
export const bare = (url: string): string => url.replace(/^https?:\/\//, '').replace(/\/$/, '')

/** The site of an address, or none of what is no address of the web. */
export function siteOf(url: string): string {
  const found = URL.canParse(url) ? new URL(url) : undefined
  return found && (found.protocol === 'http:' || found.protocol === 'https:') ? found.host : ''
}
