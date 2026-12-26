<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { timeOfDay } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Pill from '../ui/Pill.svelte'

  /** Somebody is helping on the server: until when, and the way to end it now. */
  let { until }: { until: number } = $props()

  const app = useApp()
</script>

<div class="mx-auto w-full max-w-120 flex-none px-3 pt-3" role="status">
  <Pill>
    <IconTile icon="users" tone="pillOrange" size={40} />
    <div class="flex min-w-0 flex-1 flex-col">
      <span class="line-clamp-2 text-14 leading-4.5 font-semibold text-white">{t.visit.title(app.workspace?.serverName)}</span>
      <span class="text-13 text-pill-muted tabular-nums">{t.visit.until(timeOfDay(until))}</span>
    </div>
    <Button look="light" class="h-11 px-4" onclick={() => app.ask({ type: 'endVisit' }).catch(() => {})}>{t.visit.end}</Button>
  </Pill>
</div>
