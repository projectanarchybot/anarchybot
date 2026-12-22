import { describe, expect, it } from 'vitest'
import { isPassedAsKey, modifiersOf, mouseInput } from './input'

const pressed = (key: string, more: Partial<KeyboardEvent> = {}) => ({ key, ctrlKey: false, metaKey: false, ...more }) as KeyboardEvent

describe('what the person does on the picture', () => {
  it('counts the modifiers as the browser does', () => {
    expect(modifiersOf({ altKey: true, ctrlKey: false, metaKey: false, shiftKey: true })).toBe(9)
  })

  it('lands where it was on the page, however small the picture is', () => {
    const event = { button: 0, buttons: 1, detail: 1, altKey: false, ctrlKey: false, metaKey: false, shiftKey: false } as MouseEvent
    expect(mouseInput('down', event, { x: 100, y: 50, scale: 0.5 })).toMatchObject({ x: 200, y: 100, button: 'left' })
  })

  it('passes keys as keys and leaves writing and pasting to the field', () => {
    expect(isPassedAsKey(pressed('Enter'))).toBe(true)
    expect(isPassedAsKey(pressed('a', { ctrlKey: true }))).toBe(true)
    expect(isPassedAsKey(pressed('a'))).toBe(false)
    expect(isPassedAsKey(pressed('v', { metaKey: true }))).toBe(false)
  })
})
