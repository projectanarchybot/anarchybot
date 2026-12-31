/** The words of the extension, which is not part of the program and carries its own language. */
import en from './extension-en'
import es from './extension-es'
import pt from './extension-pt'
import { tongueOf } from '../../tongue'

export const extensionWords = (language: string) => ({ pt, en, es })[tongueOf(language)]
