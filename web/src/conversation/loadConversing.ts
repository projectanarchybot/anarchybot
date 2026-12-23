import { later } from '../lib/lazy'

export const loadConversing = later(() => import('./conversing'))
