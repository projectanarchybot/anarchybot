<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import { dateOf } from '../lib/page-format'
  import { addDays, dayLabel } from '../things/dates'
  import Row from '../things/Row.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  /** How many of the latest days are shown, and how far back they are looked for. */
  const LATEST = 3
  const DAYS_BACK = 30

  const app = useApp()
  const now = Date.now()
  const written = latest(() => {
    void app.workspace?.itemsRev
    // The list begins with the oldest day, so only the latest weeks are asked.
    return () => app.ask({ type: 'items', kind: 'diary', from: dateOf(addDays(now, -DAYS_BACK)), page: 0 })
  })
  const days = $derived([...(written.value ?? [])].sort((a, b) => (b.day ?? '').localeCompare(a.day ?? '')).slice(0, LATEST))
</script>

{#if days.length > 0}
  <section class="aside-card">
    <div class="flex items-center gap-3">
      <IconTile icon={more.notebookPen} tone="orange" />
      <h2 class="text-16 font-semibold">{t.about.diary}</h2>
    </div>
    {#each days as day (day.id)}
      <Row view={{ lead: null, title: day.title, sub: day.day && dayLabel(day.day, now) }} />
    {/each}
  </section>
{/if}
