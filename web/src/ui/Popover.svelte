<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLAttributes } from 'svelte/elements'
  import GrabHandle from './GrabHandle.svelte'
  import { narrow } from '../lib/app.svelte'

  type Props = HTMLAttributes<HTMLDivElement> & {
    id: string
    element?: HTMLElement
    /** On a phone it rises from below, over a veil, instead of hanging where it was opened. */
    sheet?: boolean
    children: Snippet
  }
  let { element = $bindable(), sheet = false, children, ...rest }: Props = $props()
</script>

<!--
  A popover of the browser: it closes with Escape or a press outside, and gives the focus back.
  Whoever uses it says where it goes: `--top` or `--bottom`, `--left` or `--right`, and `--width`.
-->
<!-- Named: set through the spread, a bare `popover` would make one that nothing closes. -->
<div popover="auto" class={{ sheet }} bind:this={element} {...rest}>
  {#if sheet && narrow.current}
    <GrabHandle />
    <div class="h-3"></div>
  {/if}
  {@render children()}
</div>

<style>
  [popover] {
    position: fixed;
    inset: var(--top, auto) var(--right, auto) var(--bottom, auto) var(--left, auto);
    width: min(var(--width), calc(100% - 32px));
    max-height: calc(100% - var(--top, var(--bottom, 0px)) - 16px);
    margin: 0;
    overflow-y: auto;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 26px;
    background: var(--card);
    color: var(--ink);
    box-shadow: 0 18px 48px #00000033;
  }

  [popover]:popover-open {
    animation: drop 120ms ease-out;
  }

  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }

  @media (width < 820px) {
    .sheet {
      inset: auto 0 8px;
      width: calc(100% - 16px);
      max-height: calc(100% - 56px);
      margin: 0 auto;
      padding: 0 8px 16px;
      border-radius: 40px;
      background: var(--panel);
    }

    .sheet::backdrop {
      background: var(--veil);
    }

    .sheet:popover-open {
      animation: rise 240ms ease-out;
    }

    @keyframes rise {
      from {
        translate: 0 100%;
      }
    }
  }
</style>
