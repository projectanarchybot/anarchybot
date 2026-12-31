import { afterEach, describe, expect, it, vi } from 'vitest'
import { chooseMicrophone, openMicrophone } from './mic'

const stream = {} as MediaStream

function browser(there: string[]) {
  const asked: MediaStreamConstraints['audio'][] = []
  const kept = new Map<string, string>()
  vi.stubGlobal('localStorage', {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => kept.set(key, value),
    removeItem: (key: string) => kept.delete(key),
  })
  vi.stubGlobal('navigator', {
    mediaDevices: {
      getUserMedia: ({ audio }: MediaStreamConstraints) => {
        asked.push(audio)
        const wanted = typeof audio === 'object' ? (audio.deviceId as { exact: string } | undefined)?.exact : undefined
        return wanted && !there.includes(wanted) ? Promise.reject(new DOMException('gone', 'OverconstrainedError')) : Promise.resolve(stream)
      },
    },
  })
  return asked
}

afterEach(() => vi.unstubAllGlobals())

describe('the microphone a person chose', () => {
  it('is the one asked for', async () => {
    const asked = browser(['usb'])
    chooseMicrophone('usb')
    expect(await openMicrophone({ echoCancellation: true })).toEqual({ stream, fellBack: false })
    expect(asked).toEqual([{ echoCancellation: true, deviceId: { exact: 'usb' } }])
  })

  it('gives way to the one of the system when it is gone, which is said', async () => {
    const asked = browser([])
    chooseMicrophone('usb')
    expect(await openMicrophone()).toEqual({ stream, fellBack: true })
    expect(asked.at(-1)).toBe(true)
  })

  it('is the one of the system when none was chosen', async () => {
    const asked = browser([])
    chooseMicrophone()
    expect(await openMicrophone()).toEqual({ stream, fellBack: false })
    expect(asked).toEqual([true])
  })

  it('does not turn a no of the person into another question', async () => {
    browser(['usb'])
    chooseMicrophone('usb')
    navigator.mediaDevices.getUserMedia = () => Promise.reject(new DOMException('no', 'NotAllowedError'))
    await expect(openMicrophone()).rejects.toThrow('no')
  })
})
