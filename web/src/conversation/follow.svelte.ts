import type { Attachment } from 'svelte/attachments'

const NEAR_THE_END = 48

/**
 * Keeps the end of the conversation in view while text arrives, until the person scrolls up to read.
 * Runs after the browser has measured the page and before it paints, so it never forces a second measure.
 */
/** Holds what is being read in its place while what is above it changes height. */
export type Keeper = {
  /** `false` when it has nothing to hold on to. */
  restore(): boolean
  hold(message: HTMLElement): void
}

export class Follower {
  /** Only in a long conversation, where messages take their height as they come into sight. */
  keeper: Keeper | undefined
  #pinned = $state(true)
  #height = 0
  #top = 0
  #scroller: HTMLElement | undefined
  /** The first message, watched to know when older ones were put above it. */
  #first: string | undefined
  #firstNow: () => string | undefined

  constructor(first: () => string | undefined) {
    this.#firstNow = first
  }

  /** The person went up to read. */
  get away(): boolean {
    return !this.#pinned
  }

  toEnd(): void {
    this.#pinned = true
    if (this.#scroller) this.#scroller.scrollTop = this.#scroller.scrollHeight
  }

  /** Brings a message to the middle of what is seen, and stays there. */
  show(message: HTMLElement): void {
    this.#pinned = false
    message.scrollIntoView({ block: 'center' })
    this.keeper?.hold(message)
    if (!this.#scroller) return
    // What is above it is already in place: nothing is left to make up for.
    this.#first = this.#firstNow()
    this.#height = this.#scroller.scrollHeight
    this.#top = this.#scroller.scrollTop
  }

  attach: Attachment<HTMLElement> = (scroller) => {
    this.#scroller = scroller
    this.#pinned = true
    this.#first = this.#firstNow()
    this.toEnd()

    const settle = () => {
      const height = scroller.scrollHeight
      const first = this.#firstNow()
      if (this.#pinned) scroller.scrollTop = height
      else if (!this.keeper?.restore() && first !== this.#first) scroller.scrollTop += height - this.#height
      this.#first = first
      this.#height = height
    }
    const sizes = new ResizeObserver(settle)
    sizes.observe(scroller)
    if (scroller.firstElementChild) sizes.observe(scroller.firstElementChild)

    const onscroll = () => {
      const { scrollTop, scrollHeight, clientHeight } = scroller
      if (scrollHeight - scrollTop - clientHeight < NEAR_THE_END) this.#pinned = true
      // Text may have arrived since the last frame: being far from the end only counts if the person went up.
      else if (scrollTop < this.#top) this.#pinned = false
      this.#top = scrollTop
    }
    scroller.addEventListener('scroll', onscroll, { passive: true })

    return () => {
      sizes.disconnect()
      scroller.removeEventListener('scroll', onscroll)
      this.#scroller = undefined
    }
  }
}

/** Calls once when the element gets close to the visible part of the scroller. */
export function whenNear(callback: () => void): Attachment<HTMLElement> {
  return (element) => {
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry?.isIntersecting) return
        observer.disconnect()
        callback()
      },
      { root: element.closest('[data-scroller]'), rootMargin: '1200px 0px 0px' },
    )
    observer.observe(element)
    return () => observer.disconnect()
  }
}
