let loading: Promise<typeof import('./kept')> | undefined

/**
 * What a browser keeps of a conversation comes after the first screen. One promise for all who ask,
 * so that what they ask of it is done in the order they asked.
 */
export const loadKept = () => (loading ??= import('./kept'))
