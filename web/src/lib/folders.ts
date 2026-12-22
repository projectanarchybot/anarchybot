/** The folder that holds this one. */
export const parentFolder = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf('/'))) || path

/** A folder as the server knows it, without the slash left by typing or completing. */
export const wholeFolder = (path: string): string => path.trim().replace(/(?<=.)\/+$/, '')
