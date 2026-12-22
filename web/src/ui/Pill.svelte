<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    /** Light around the edge. Only for who is working right now. */
    lit?: boolean
    lead: Snippet
    top: string
    bottom: string
    end?: Snippet
  }
  let { lit = false, lead, top, bottom, end }: Props = $props()
</script>

<div class={['edge', lit && 'lit']}>
  {#if lit}<span class="light" aria-hidden="true"></span>{/if}
  <div class="pill @container">
    <div class="flex h-16 items-center gap-3 px-3">
      {@render lead()}
      <div class="flex min-w-0 flex-1 flex-col">
        <span class="truncate text-12 text-pill-muted">{top}</span>
        <span class="truncate text-14 leading-5 font-semibold text-white">{bottom}</span>
      </div>
      {@render end?.()}
    </div>
  </div>
</div>

<style>
  .edge {
    position: relative;
    flex: none;
    border-radius: 36px;
  }

  .lit {
    overflow: hidden;
    padding: 2px;
    background: #33383e;
    box-shadow: 0 6px 22px #8b72ff47;
  }

  /* A disc behind the pill turns, and only its rim shows. Turning is cheap: nothing is painted again. */
  .light {
    position: absolute;
    top: 50%;
    left: -20px;
    width: calc(100% + 40px);
    aspect-ratio: 1;
    border-radius: 50%;
    background: conic-gradient(
      from 90deg,
      #33383e 0 38%,
      #3b8bff 52%,
      #8b72ff 64%,
      #ff5fa2 76%,
      #ff8a3d 88%,
      #33383e
    );
    translate: 0 -50%;
    animation: turn 2.4s linear infinite;
  }

  .pill {
    position: relative;
    border-radius: 34px;
    background: var(--pill);
  }

  .edge:not(.lit) .pill {
    box-shadow: inset 0 0 0 1px var(--pill-line);
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
</style>
