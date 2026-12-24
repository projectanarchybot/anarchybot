import { expect, type Page } from '@playwright/test'

/** The quiet conversation of the made-up project, with the voice on. */
export const VOICE = '/?scene=still&voice=on#/conversa/agenda'

export const TALK = {
  /** As a microphone that hears something all the time: the fake one of the browser only beeps. */
  hum: () => {
    navigator.mediaDevices.getUserMedia = () => {
      const context = new AudioContext()
      const tone = context.createOscillator()
      const microphone = context.createMediaStreamDestination()
      tone.connect(microphone)
      tone.start()
      return Promise.resolve(microphone.stream)
    }
  },
  /** As a browser where the person said no. */
  deny: () => {
    navigator.mediaDevices.getUserMedia = () => Promise.reject(new DOMException('no', 'NotAllowedError'))
  },
  /** As a browser where the person said no to the camera alone. */
  denyCamera: () => {
    const asked = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices)
    navigator.mediaDevices.getUserMedia = (wanted) => (wanted?.video ? Promise.reject(new DOMException('no', 'NotAllowedError')) : asked(wanted))
  },
  /** As a computer where the person picks a screen to show. */
  screen: () => {
    navigator.mediaDevices.getDisplayMedia = () => {
      const canvas = Object.assign(document.createElement('canvas'), { width: 320, height: 200 })
      const pen = canvas.getContext('2d')
      setInterval(() => {
        if (!pen) return
        pen.fillStyle = '#4a90d9'
        pen.fillRect(0, 0, 320, 200)
      }, 100)
      return Promise.resolve(canvas.captureStream(10))
    }
  },
}

/** Presses the microphone and keeps it down. */
export async function holdMic(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Falar' }).hover()
  await page.mouse.down()
  await expect(page.getByText('Solte o dedo ou toque na seta para enviar.')).toBeVisible()
}

/** Waits until some of it was recorded: a press right away would send nothing. A slow machine may not see each second. */
export const recorded = (page: Page) => expect(page.getByText(/\b0:0[1-9]\b/)).toBeVisible()

/** Says something, and lets go once some of it is recorded. */
export async function speak(page: Page): Promise<void> {
  await holdMic(page)
  await recorded(page)
  await page.mouse.up()
  await expect(page.getByRole('button', { name: 'Tocar o áudio' })).toBeVisible()
}

/** A spoken question with its answer written, and the button to listen to it in sight. */
export async function answeredAloud(page: Page): Promise<void> {
  await speak(page)
  await expect(page.getByRole('button', { name: 'Ouvir' })).toBeVisible()
}
