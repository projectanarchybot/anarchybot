/** How much of the whole, in whole percent, never more than all of it. */
export const percentOf = (part: number, whole: number): number => Math.min(100, Math.round((part / whole) * 100))
