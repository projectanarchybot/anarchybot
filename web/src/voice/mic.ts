/** Which microphone this browser listens with. Its names and ids are of the browser, so it keeps the choice. */
import { remembered } from '../lib/storage'

const KEY = 'microphone'
/** What the browser says of a device that is not there to be opened. */
const GONE = ['OverconstrainedError', 'NotFoundError', 'NotReadableError']

export const chosenMicrophone = (): string | undefined => remembered.read(KEY)

/** Without one, the one of the system. */
export const chooseMicrophone = (id?: string): void => remembered.write(KEY, id)

/** The chosen one, or that of the system when the chosen one is gone, which `fellBack` says. */
export async function openMicrophone(wanted?: MediaTrackConstraints): Promise<{ stream: MediaStream; fellBack: boolean }> {
  const deviceId = chosenMicrophone()
  if (deviceId) {
    try {
      return { stream: await navigator.mediaDevices.getUserMedia({ audio: { ...wanted, deviceId: { exact: deviceId } } }), fellBack: false }
    } catch (error) {
      if (!(error instanceof DOMException && GONE.includes(error.name))) throw error
    }
  }
  return { stream: await navigator.mediaDevices.getUserMedia({ audio: wanted ?? true }), fellBack: deviceId !== undefined }
}

/** How a call and a meeting being noted take the sound, so that the bot does not hear itself. */
export const CLEARED = { echoCancellation: true, noiseSuppression: true, autoGainControl: true }
