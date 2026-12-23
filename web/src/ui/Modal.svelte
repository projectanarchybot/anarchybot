<script lang="ts">
  import type { Snippet } from 'svelte'
  import { modal } from './modal'

  type Props = {
    /** The id of the title inside. */
    labelledby: string
    onclose: () => void
    /** Width of the card on a screen with room. On a phone it is a sheet from below, as wide as the screen. */
    width?: number
    /** A search sits higher, and on a phone takes the whole screen. A tall one keeps its height, with its end in view. */
    placement?: 'search' | 'tall'
    children: Snippet
  }
  let { labelledby, onclose, width = 600, placement, children }: Props = $props()

  /** A press that began inside and ended outside, as when selecting text, is not a press outside. */
  let pressed: EventTarget | null = null
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (Escape does the same, through oncancel) -->
<dialog
  class={placement}
  style:--width="{width}px"
  aria-labelledby={labelledby}
  {@attach modal}
  oncancel={(event) => {
    event.preventDefault()
    onclose()
  }}
  onpointerdown={(event) => (pressed = event.target)}
  onclick={(event) => event.target === event.currentTarget && pressed === event.currentTarget && onclose()}
>
  <div class="flex min-h-0 grow flex-col">{@render children()}</div>
</dialog>

<style>
  dialog {
    --top: max(16px, calc(50% - 254px));
    position: fixed;
    inset: var(--top) 0 auto;
    flex-direction: column;
    width: min(var(--width), calc(100% - 32px));
    /* A tall one scrolls inside instead of going past the end of the window. */
    max-height: calc(100% - var(--top) - 16px);
    margin: 0 auto;
    overflow: hidden;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 28px;
    background: var(--panel);
    color: var(--ink);
    box-shadow: 0 32px 80px #00000059;
  }

  dialog[open] {
    display: flex;
    animation: rise 240ms ease-out;
  }

  dialog.search {
    --top: min(110px, 14%);
  }

  dialog.tall {
    --top: max(16px, calc(50% - 386px));
    height: min(772px, calc(100% - var(--top) - 16px));
    border-radius: 32px;
  }

  dialog::backdrop {
    background: var(--veil);
    animation: darken 240ms ease-out;
  }

  @keyframes rise {
    from {
      opacity: 0;
      translate: 0 8px;
    }
  }

  @keyframes darken {
    from {
      opacity: 0;
    }
  }

  @media (width < 820px) {
    dialog {
      inset: auto 0 8px;
      width: calc(100% - 16px);
      max-height: calc(100% - 56px);
      border-radius: 40px;
    }

    dialog[open] {
      animation-name: sheet;
    }

    dialog.search {
      inset: 0;
      width: 100%;
      max-width: 100%;
      height: 100%;
      max-height: 100%;
      border: 0;
      border-radius: 0;
      background: var(--window);
    }

    dialog.search[open] {
      animation-name: rise;
    }

    @keyframes sheet {
      from {
        translate: 0 100%;
      }
    }
  }
</style>
