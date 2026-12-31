import { describe, expect, it } from 'vitest'
import { noteProblem, problems } from '../lib/problems'
import { Refusal } from '../lib/protocol'
import pt from '../lib/words/pages/pt'
import { device, reportText } from './report'

const words = pt.helpDesk.file

describe('the file of a problem', () => {
  // Catches a message of an error, which may quote a name, an address or a conversation.
  it('carries of an error only what sort it was and its code', () => {
    const private_ = 'Marina <marina@exemplo.com> disse: o segredo é 1234, https://casa.exemplo.com'
    const error = new Refusal('server', private_, 'K3F9')
    noteProblem(error, new Date(2026, 11, 26, 14, 3).getTime())
    noteProblem(error)
    noteProblem(new Error(private_))
    expect(problems()).toHaveLength(1)
    const text = reportText(words, 'A foto não abre', { version: '1.4.0', device: 'Android, Chrome', errors: problems() })
    expect(text).toBe(
      'anarchy: um problema\n\nO que aconteceu:\nA foto não abre\n\nDados do programa:\nVersão: 1.4.0\nAparelho: Android, Chrome\nÚltimos erros:\n- 2026-12-26 14:03 server K3F9\n',
    )
  })

  it('has nothing of the program once that is left out', () => {
    expect(reportText(words, '  ')).toBe('anarchy: um problema\n\nO que aconteceu:\n(nada escrito)\n')
  })

  // Catches the whole of what a browser says of itself, which may name the device of the person.
  it('names a device by its system and browser only', () => {
    const agent = 'Mozilla/5.0 (Linux; Android 16; Celular da Marina) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36'
    expect(device(agent)).toBe('Android, Chrome')
    expect(device('something else')).toBe('?')
  })
})
