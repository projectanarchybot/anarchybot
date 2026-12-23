import { describe, expect, it } from 'vitest'
import { isBank, passwordsIn } from './csv'

describe('the file of a browser', () => {
  it('reads what Chrome writes, with quotes and commas in a password', () => {
    const file = 'name,url,username,password,note\r\nloja,https://www.mercadoexemplo.com/login,marina,"a,b""c",\r\n'
    expect(passwordsIn(file)).toEqual([{ site: 'mercadoexemplo.com', user: 'marina', password: 'a,b"c' }])
  })

  it('reads what Firefox and Safari write', () => {
    const firefox = '\uFEFF"url","username","password","httpRealm"\n"https://luz.exemplo.com","marina","um",""\n'
    const safari = 'Title,URL,Username,Password,Notes,OTPAuth\nEscola,https://escola.exemplo.com/,marina,dois,,\n'
    expect(passwordsIn(firefox)?.map((one) => one.site)).toEqual(['luz.exemplo.com'])
    expect(passwordsIn(safari)).toEqual([{ site: 'escola.exemplo.com', user: 'marina', password: 'dois' }])
  })

  it('keeps one for each site and name, and none that travels unprotected', () => {
    const file =
      'url,username,password\nhttp://aberto.exemplo.com,marina,um\nhttps://luz.exemplo.com/a,marina,velha\nhttps://luz.exemplo.com/b,marina,nova\nandroid://app,marina,tres\nhttps://vazio.exemplo.com,marina,\n'
    expect(passwordsIn(file)).toEqual([{ site: 'luz.exemplo.com', user: 'marina', password: 'nova' }])
  })

  it('refuses a file that is something else', () => {
    expect(passwordsIn('data,valor\n1,2\n')).toBeUndefined()
    expect(passwordsIn('')).toBeUndefined()
  })

  it('knows a bank by its address', () => {
    expect(isBank('banco.exemplo.com')).toBe(true)
    expect(isBank('mercadoexemplo.com')).toBe(false)
  })
})
