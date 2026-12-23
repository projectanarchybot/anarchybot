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
    const resting = setTimeout(() => conversation.trim(KEPT), REST_MS)
    return () => clearTimeout(resting)
  })

  /**
   * Draws only what is near the screen (see the styles), and keeps what is being read in its place
   * as messages take their real height: the browser does not do it for all.
   */
  const near: Attachment<HTMLElement> = (marker) => {
    const scroller = marker.closest<HTMLElement>('[data-scroller]')!
    const messages = scroller.getElementsByTagName('article')
    let anchor: HTMLElement | undefined
    let top = 0

    const hold = (message: HTMLElement | undefined) => {
      anchor = message
      top = message?.offsetTop ?? 0
    }

    /** The first message with something below the top of what is seen. */
    const note = () => {
      const seen = scroller.scrollTop + (scroller.firstElementChild as HTMLElement).offsetTop
      let from = 0
      let to = messages.length
      while (from < to) {
        const middle = (from + to) >> 1
        const message = messages[middle]!
        if (message.offsetTop + message.offsetHeight > seen) to = middle
        else from = middle + 1
      }
      hold(messages[from])
    }

    scroller.dataset.long = ''
    scroller.addEventListener('scroll', note, { passive: true })
    note()
    follower.keeper = {
      hold,
      restore() {
        if (!anchor?.isConnected) return false
        const moved = anchor.offsetTop - top
        if (moved !== 0) scroller.scrollTop += moved
        top = anchor.offsetTop
        return true
      },
    }
    return () => {
      scroller.removeEventListener('scroll', note)
      delete scroller.dataset.long
      follower.keeper = undefined
    }
  }
</script>

<span hidden {@attach near}></span>

<style>
  /*
   * The browser keeps the height each one had, and still finds, reads aloud and links to what it
   * does not draw. The room around each, taken back outside, keeps what it draws at its edges.
   */
  :global([data-long] article) {
    margin: -8px;
    padding: 8px;
  }

  :global([data-long] article:not(:nth-last-child(-n + 3))) {
    content-visibility: auto;
    contain-intrinsic-size: auto 96px;
  }

  :global([data-long] article[data-found]) {
    border-radius: 24px;
    box-shadow: none;
  }
</style>
