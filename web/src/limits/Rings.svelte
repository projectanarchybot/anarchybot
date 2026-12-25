<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Icon from '../ui/Icon.svelte'
  import { BARS, nameOf, nextOf, ringsOf } from './limits'

  /**
   * `beside`: one next to the other, where the bar is short of height. `low`: the block at the foot
   * of the open menu, with the account that answers now and the one that comes after it.
   */
  type Props = { beside?: boolean; low?: boolean }
  let { beside = false, low = false }: Props = $props()

  const app = useApp()
  /** The server is not asked again sooner than this. */
  const EVERY_MS = 60_000

  /** Changes when a turn of any bot ends. */
  const ended = $derived(Math.max(0, ...(app.workspace?.agents.map((agent) => agent.freeSince ?? 0) ?? [])))
  let askedAt = -Infinity

  // Once when the page opens, and after a turn: at once, or when a minute has gone by since the last time.
  $effect(() => {
    void ended
    const timer = setTimeout(
      () => {
        askedAt = performance.now()
        // A refusal is already logged by the connection, and the rings stay as they were.
        void app.askLimits().catch(() => {})
      },
      Math.max(0, askedAt + EVERY_MS - performance.now()),
    )
    return () => clearTimeout(timer)
  })

  const rings = $derived(ringsOf(app.limits ?? []))
</script>

{#snippet circle(ring: (typeof rings)[number], width: string)}
  <svg class="absolute inset-0 -rotate-90" viewBox="0 0 36 36" fill="none" stroke-width={width} aria-hidden="true">
    <circle cx="18" cy="18" r="16" stroke={ring.left === 0 ? BARS[ring.tone] : 'var(--line)'} />
    {#if ring.left > 0}
      <circle cx="18" cy="18" r="16" stroke={BARS[ring.tone]} stroke-linecap="round" pathLength="100" stroke-dasharray="{ring.left} 100" />
    {/if}
  </svg>
{/snippet}

{#if low}
  {#if rings.length > 0}
    <!-- Half of the panel: any more of it and the quiet line stops reading over the sea. -->
    <ul class="mb-1.5 flex w-full flex-none gap-1 rounded-[18px] bg-panel/50 p-1">
      {#each rings as ring (ring.engine)}
        {const name = $derived(nameOf(ring.account))}
        {const then = $derived(nextOf(app.limits ?? [], ring.engine))}
        <!-- Each as wide as what it says, so that no name is cut while the other has room to spare. -->
        <li class="min-w-0 flex-auto">
          <button type="button" class="finger flex min-h-11 w-full items-center gap-1.5 rounded-[14px] px-1 text-left" onclick={() => app.showLimits()}>
            <BrandMark src={markOf(ring.engine)} size={24} />
            <span class="flex min-w-0 flex-col">
              <span class="flex text-13 leading-[18px] font-semibold tabular-nums">
                <span class="truncate">{name}</span><span aria-hidden="true">,&nbsp;</span>
                {#if ring.left === 0}
                  <span class="flex items-center text-red-ink"><Icon name="clock" size={14} /><span class="sr-only">{t.limits.atLimit}</span></span>
                {:else}
                  <!-- A colour that warns is a mark, not the ink: none reads well on every background. -->
                  <span class="flex flex-none items-center gap-0.5">
                    {ring.left}%{#if ring.tone !== 'green'}<span class="size-1.5 rounded-full" style:background={BARS[ring.tone]} aria-hidden="true"></span>{/if}
                  </span>
                {/if}
              </span>
              {#if then}<span class="truncate text-12 leading-4 text-muted">{t.limits.after(nameOf(then))}</span>{/if}
              <!-- What the mark says to who sees it, after what is written. -->
              <span class="sr-only">{t.limits.partOf(engineNames[ring.engine])}</span>
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
  <ul class={['mb-1.5 flex w-full flex-none', beside ? '' : 'flex-col gap-1']}>
    <!-- The name comes first in the page, so that what is said of the button begins with what is seen in it. -->
    {#each rings as ring (ring.engine)}
      {const name = $derived(engineNames[ring.engine])}
      <li class="min-w-0 flex-1">
        <button
          type="button"
          class="flex h-16 w-full flex-col-reverse items-center justify-center gap-1 rounded-[18px]"
          aria-label={ring.left === 0 ? t.limits.ringAtLimit(name) : t.limits.ring(name, ring.left)}
          onclick={() => app.showLimits()}
        >
          <span class="flex min-w-0 items-center gap-1 text-12 font-medium text-muted">
            {#if !beside}<BrandMark src={markOf(ring.engine)} size={14} />{/if}{name}
          </span>
          <span class="relative flex size-9 items-center justify-center">
            {@render circle(ring, '4')}
            {#if ring.left === 0}
              <span class="flex text-red-ink"><Icon name="clock" size={16} /></span>
            {:else}
              <span class="text-12 font-semibold tabular-nums">{ring.left}</span>
            {/if}
          </span>
        </button>
      </li>
    {/each}
  </ul>
{/if}
