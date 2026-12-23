/** What was shared to the installed program, as `sw.js` kept it. */
export type Shared = { text: string; files: File[] }

const SHARED = 'shared'

export async function readShared(): Promise<Shared> {
  const cache = await caches.open(SHARED)
  const files: File[] = []
  for (let kept = await cache.match('/shared/0'); kept; kept = await cache.match(`/shared/${files.length}`)) {
    const name = decodeURIComponent(kept.headers.get('x-name') ?? '') || String(files.length)
    files.push(new File([await kept.blob()], name, { type: kept.headers.get('content-type') ?? '' }))
  }
  return { text: (await (await cache.match('/shared/text'))?.text()) ?? '', files }
}

export const forgetShared = (): Promise<boolean> => caches.delete(SHARED)
