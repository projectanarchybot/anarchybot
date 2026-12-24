/** The words of the extension, which is not part of the program and carries its own language. */
import en from './extension-en'
import pt from './extension-pt'

export const extensionWords = (language: string) => (language.startsWith('pt') ? pt : en)
