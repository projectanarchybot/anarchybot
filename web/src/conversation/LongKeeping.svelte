<script lang="ts">
  import type { Attachment } from 'svelte/attachments'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { Follower } from './follow.svelte'

  type Props = { conversation: ConversationView; follower: Follower }
  let { conversation, follower }: Props = $props()

  /** At rest at the end with more than this in the page, the oldest are let go. */
  const MOST = 300
  const KEPT = 100
  const REST_MS = 4000

  // Scrolling up brings them back, as older pages come.
  $effect(() => {
    if (follower.away || conversation.messages.length <= MOST) return
    const resting = setTimeout(() => conversation.trim(KEPT, true), REST_MS)
    return () => clearTimeout(resting)
  })

  /**
   * Draws only what is near the screen (see the styles), and keeps what is being read in its place
   * as messages take their real height: the browser does not do it for all.
   */
  const near: Attachment<HTMLElement> = (marker) => {
    const scroller = marker.closest<HTMLElement>('[data-scroller]')!
    const groups = scroller.getElementsByClassName('thread-group') as HTMLCollectionOf<HTMLElement>
    let anchor: HTMLElement | undefined
    let top = 0
    /** Where the list was put to keep the anchor in its place. */
    let put: number | undefined

    /** How far down the list a message is. Inside a box that can be skipped, it may count from the box. */
    const topOf = (message: HTMLElement) => {
      const box = message.parentElement!
      return (message.offsetParent === box ? box.offsetTop : 0) + message.offsetTop
    }

    const hold = (message: HTMLElement | undefined) => {
      anchor = message
      top = message ? topOf(message) : 0
    }

    /** Which of them, in the order they stand, is the first with something below `seen`. */
    const first = (among: ArrayLike<HTMLElement>, seen: number, topOfOne: (one: HTMLElement) => number) => {
      let from = 0
      let to = among.length
      while (from < to) {
        const middle = (from + to) >> 1
        const one = among[middle]!
        if (topOfOne(one) + one.offsetHeight > seen) to = middle
        else from = middle + 1
      }
      return from
    }

    /** The first message with something below the top of what is seen. */
    const note = () => {
      const seen = scroller.scrollTop + (scroller.firstElementChild as HTMLElement).offsetTop
      // The box first: asking a message where it is lays out the whole of one that was skipped.
      for (let at = first(groups, seen, (box) => box.offsetTop); at < groups.length; at++) {
        const messages = groups[at]!.getElementsByTagName('article')
        const message = messages[first(messages, seen, topOf)]
        if (message) return hold(message)
      }
      hold(undefined)
    }

    /**
     * Told that it may skip a box, the browser lays it out empty once before it knows whether to: the
     * list is then shorter than where it is being read, and takes the person elsewhere. So each keeps
     * the height it is drawn with until the browser knows.
     */
    const letSkip = () => {
      const drawn = Array.from(groups).flatMap((box) => {
        const top = box.firstElementChild as HTMLElement
        const end = box.lastElementChild as HTMLElement
        const messages = Array.from(box.getElementsByTagName('article'), (one) => [one, one.offsetHeight] as const)
        return [[box, end.offsetTop + end.offsetHeight - top.offsetTop] as const, ...messages]
      })
      // With the room around each: see the styles.
      for (const [one, height] of drawn) one.style.minHeight = `${height + 16}px`
      scroller.dataset.long = ''
      requestAnimationFrame(() => requestAnimationFrame(() => drawn.forEach(([one]) => (one.style.minHeight = ''))))
    }

    /**
     * Not after a scroll of our own: nobody read elsewhere, and what came near still has the height the browser guessed,
     * so the anchor would pass to a message above the one being read and take it along as that one is drawn.
     */
    const scrolled = () => {
      if (scroller.scrollTop !== put) note()
      put = undefined
    }

    letSkip()
    scroller.addEventListener('scroll', scrolled, { passive: true })
    note()
    follower.keeper = {
      hold,
      restore() {
        if (!anchor?.isConnected) return false
        const moved = topOf(anchor) - top
        if (moved !== 0) {
          scroller.scrollTop += moved
          put = scroller.scrollTop
        }
        top += moved
        return true
      },
    }
    return () => {
      scroller.removeEventListener('scroll', scrolled)
      delete scroller.dataset.long
      follower.keeper = undefined
    }
  }
</script>

<span hidden {@attach near}></span>

<style>
  /*
   * The browser keeps the height each one had, and still finds, reads aloud and links to what it
   * does not draw. The messages are skipped by whole groups, and by themselves only in the two
   * groups of the end: the browser looks at each thing it may skip at every frame, so thousands of
   * them make every key slow. The room around each, taken back outside, keeps what it draws at its
   * edges.
   */
  :global([data-long] .thread-group) {
    display: flex;
    flex-direction: column;
    gap: inherit;
    margin: -8px;
    padding: 8px;
    content-visibility: auto;
  }

  :global([data-long] article) {
    margin: -8px;
    padding: 8px;
  }

  :global([data-long] .thread-group[data-end] article) {
    content-visibility: auto;
    contain-intrinsic-size: auto 96px;
  }

  /* The newest are drawn whole, so that the end is where it looks to be. */
  :global([data-long] [data-end] article:nth-last-child(-n + 3)) {
    content-visibility: visible;
  }

  :global([data-long] article[data-found]) {
    border-radius: 24px;
    box-shadow: none;
  }
</style>
