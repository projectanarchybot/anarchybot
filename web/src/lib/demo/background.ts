/** The background of the made-up person: kept while the tab lives, their photo with it. */
import type { Background, BackgroundChoice } from '../protocol'

export class DemoBackground {
  #tell: (background: Background) => void
  #choice: BackgroundChoice = { way: 'home', scene: 'mountains', hour: true, daily: false, plain: false }
  #photo: Background['photo']
  /** Where the photo is shown from. */
  address = ''

  constructor(tell: (background: Background) => void) {
    this.#tell = tell
  }

  set(choice: BackgroundChoice): undefined {
    this.#choice = choice
    this.#told()
  }

  keepPhoto(photo: Blob, color: string): void {
    this.address = URL.createObjectURL(photo)
    this.#photo = { color, taken: Date.now() }
    this.#told()
  }

  removePhoto(): undefined {
    this.#photo = undefined
    if (this.#choice.scene === 'photo') this.#choice = { ...this.#choice, scene: 'mountains' }
    this.#told()
  }

  #told(): void {
    this.#tell({ ...this.#choice, ...(this.#photo && { photo: this.#photo }) })
  }
}
