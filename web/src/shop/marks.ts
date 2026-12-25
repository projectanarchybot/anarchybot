/**
 * The marks of the services of the store, kept apart from the others so that only the store knows of
 * them. `docs/brands-store.md` says where each came from.
 */
import { byFileName } from '../ui/brands'

export const storeMarks = byFileName(import.meta.glob<string>('../brands/store/*.webp', { eager: true, query: '?url&no-inline', import: 'default' }))
