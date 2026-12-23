import { later } from '../lib/lazy'

export const loadLong = later(() => import('./long'))
