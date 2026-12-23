<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { startOfDay, timeOfDay, whole } from '../lib/format'
  import { t } from '../lib/page-texts'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Tag from '../ui/Tag.svelte'

  /** From this delay on, in milliseconds, the way is felt as slow. */
  const SLOW = 300

  const app = useApp()

  const quality = $derived.by(() => {
    const today = startOfDay(now())
    const known = app.linkQuality()
    const drops = known?.drops.filter((at) => at >= today) ?? []
    // The quickest of the last answers says the most of the way, and the least of what was asked.
    const delay = known?.delays.length ? Math.min(...known.delays) : undefined
    return { delay, falls: drops.length, last: drops.at(-1), slow: delay !== undefined && delay >= SLOW }
  })
</script>

<!-- It comes up by itself: only where the way fell today, or is slow. -->
{#if quality.falls > 0 || quality.slow}
  <SettingsCard group="ligacao">
    {#snippet action()}
      <Tag tone={quality.slow ? 'orange' : 'green'}>
        <span class={['size-1.5 rounded-full', quality.slow ? 'bg-orange' : 'bg-green']} aria-hidden="true"></span>
        {quality.slow ? t.care.link.slow : t.care.link.good}
      </Tag>
    {/snippet}
    <dl class="flex flex-col gap-3">
      {#if quality.delay !== undefined}
        <div class="flex min-h-8 items-center">
          <dt class="flex-1 text-muted">{t.care.link.delay}</dt>
          <dd class="font-semibold tabular-nums">{whole.format(quality.delay)} ms</dd>
        </div>
      {/if}
      {#if quality.last !== undefined}
        <div class="flex min-h-8 items-center">
          <dt class="flex-1 text-muted">{t.care.link.falls}</dt>
          <dd class="font-semibold tabular-nums">{t.care.link.fell(quality.falls, timeOfDay(quality.last))}</dd>
        </div>
      {/if}
    </dl>
    {#if quality.slow}<p class="text-13 text-muted">{t.care.link.help}</p>{/if}
  </SettingsCard>
{/if}
