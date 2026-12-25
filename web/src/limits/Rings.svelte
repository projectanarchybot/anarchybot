<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { engineNames } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Icon from '../ui/Icon.svelte'
  import { ringsOf } from './limits'

  /** One next to the other, where the bar is short of height. */
  type Props = { beside: boolean }
  let { beside }: Props = $props()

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
        <span class="flex items-center gap-1 text-12 font-medium text-muted">
          {#if !beside}<BrandMark src={markOf(ring.engine)} size={14} />{/if}{name}
        </span>
        <span class="relative flex size-9 items-center justify-center">
          <svg class="absolute inset-0 -rotate-90" viewBox="0 0 36 36" fill="none" stroke-width="4" aria-hidden="true">
            <circle cx="18" cy="18" r="16" stroke={ring.left === 0 ? COLORS[ring.tone] : 'var(--line)'} />
            {#if ring.left > 0}
              <circle cx="18" cy="18" r="16" stroke={COLORS[ring.tone]} stroke-linecap="round" pathLength="100" stroke-dasharray="{ring.left} 100" />
            {/if}
          </svg>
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
