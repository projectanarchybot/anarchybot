import { expect, it } from 'vitest'
import { parentFolder, wholeFolder } from './folders'

it('finds the folder that holds another', () => {
  expect(parentFolder('~/projetos/loja')).toBe('~/projetos')
  expect(parentFolder('~')).toBe('~')
  expect(parentFolder('/srv')).toBe('/srv')
})

it('drops the slash left by completing', () => {
  expect(wholeFolder('~/projetos/loja/')).toBe('~/projetos/loja')
  expect(wholeFolder('/')).toBe('/')
})
