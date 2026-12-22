import type { PageListing } from '../lib/protocol'

/** Titles are told apart without case, as the server does. */
export const titleKey = (title: string): string => title.trim().toLowerCase()

export const pagesByTitle = (pages: PageListing[]): Map<string, string> => new Map(pages.map((page) => [titleKey(page.title), page.id]))
