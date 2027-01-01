<script lang="ts">
  import type { Snippet } from 'svelte'
  import Light from './Light.svelte'

  type Props = {
    /** Light around the edge. Only for who is working right now. */
    lit?: boolean
    lead?: Snippet
    title?: string
    detail?: string
    end?: Snippet
    /** In place of all the rest, for what is not about a bot, as a recording. */
    children?: Snippet
    /** Taller and as wide as what it holds, for the controls of a call: five are packed on a phone. */
    island?: boolean
  }
  let { lit = false, lead, title, detail, end, children, island = false }: Props = $props()
</script>

<div class={['edge', lit && 'lit', island && 'island']}>
  {#if lit}<Light />{/if}
  <!-- The island is as wide as what it holds, which a container cannot be. -->
  <div class={['pill', !island && '@container']}>
    <div class={['flex items-center', island ? 'justify-center gap-2 px-6 py-4 max-mid:gap-1 max-mid:py-4.5 max-[389px]:px-2 max-mid:has-[>:nth-child(5)]:gap-0 max-mid:has-[>:nth-child(5)]:px-1 max-mid:has-[>:nth-child(5)]:*:w-16 max-[359px]:has-[>:nth-child(5)]:*:w-14 max-[359px]:has-[>:nth-child(5)]:[&_.circle]:size-13' : 'h-16 gap-3 px-3']}>
      {#if children}
        {@render children()}
      {:else}
        {@render lead?.()}
        <div class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-14 leading-5 font-semibold text-white">{title}</span>
          {#if detail}<span class="truncate text-12 text-pill-muted">{detail}</span>{/if}
        </div>
        {@render end?.()}
      {/if}
    </div>
  </div>
</div>

<style>
  .edge {
    position: relative;
    flex: none;
    border-radius: 36px;
  }

  .island,
  .island .pill {
    border-radius: 42px;
  }

  .lit {
    overflow: hidden;
    padding: 2px;
    background: #33383e;
    box-shadow: 0 6px 22px #8b72ff47;
  }

  .pill {
    position: relative;
    border-radius: 34px;
    background: var(--pill);
  }

  .edge:not(.lit) .pill {
    box-shadow: inset 0 0 0 1px var(--pill-line);
  }
</style>
