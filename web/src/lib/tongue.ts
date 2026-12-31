import type { Language } from './preferences'

/** Of the three languages of the program, the one a tag such as `es-AR` asks for: English for any other. */
export const tongueOf = (tag: string): Language => (tag.startsWith('pt') ? 'pt' : tag.startsWith('es') ? 'es' : 'en')
