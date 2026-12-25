<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Icon from '../ui/Icon.svelte'
  import { ringsOf } from './limits'

  /**
   * `beside`: one next to the other, where the bar is short of height. `low`: each one on a line of
   * its own height, ring, name and number, in the row of the open menu.
   */
  type Props = { beside?: boolean; low?: boolean }
  let { beside = false, low = false }: Props = $props()

  const app = useApp()
  /** The server is not asked again sooner than this. */
  const EVERY_MS = 60_000
  const COLORS = { green: 'var(--green)', orange: 'var(--orange)', red: 'var(--red)' }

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
    <circle cx="18" cy="18" r="16" stroke={ring.left === 0 ? COLORS[ring.tone] : 'var(--line)'} />
    {#if ring.left > 0}
      <circle cx="18" cy="18" r="16" stroke={COLORS[ring.tone]} stroke-linecap="round" pathLength="100" stroke-dasharray="{ring.left} 100" />
    {/if}
  </svg>
{/snippet}

<ul class={['flex w-full flex-none', low ? 'gap-1 pb-1.5' : ['mb-1.5', beside ? '' : 'flex-col gap-1']]}>
  <!-- The name comes first in the page, so that what is said of the button begins with what is seen in it. -->
  {#each rings as ring (ring.engine)}
    {const name = $derived(engineNames[ring.engine])}
    <li class="min-w-0 flex-1">
      <button
        type="button"
        class={['flex w-full items-center justify-center', low ? 'h-9 gap-1.5 rounded-full' : 'h-16 flex-col-reverse gap-1 rounded-[18px]']}
        aria-label={ring.left === 0 ? t.limits.ringAtLimit(name) : t.limits.ring(name, ring.left)}
        onclick={() => app.showLimits()}
      >
        {#if low}
          <span class="relative size-5 flex-none">{@render circle(ring, '5')}</span>
        {/if}
        <span class="flex min-w-0 items-center gap-1 text-12 font-medium text-muted">
          {#if !beside}<BrandMark src={markOf(ring.engine)} size={14} />{/if}{name}
        </span>
        {#if low}
          <span class="flex-none text-12 font-semibold tabular-nums">
            {#if ring.left === 0}<span class="flex text-red-ink"><Icon name="clock" size={14} /></span>{:else}{ring.left}%{/if}
          </span>
        {:else}
          <span class="relative flex size-9 items-center justify-center">
            {@render circle(ring, '4')}
            {#if ring.left === 0}
              <span class="flex text-red-ink"><Icon name="clock" size={16} /></span>
            {:else}
              <span class="text-12 font-semibold tabular-nums">{ring.left}</span>
            {/if}
          </span>
        {/if}
      </button>
    </li>
  {/each}
</ul>
