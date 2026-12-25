<script lang="ts">
  import { roughNow } from '../lib/clock.svelte'
  import { day, daysBetween, timeOfDay } from '../lib/format'
  import { t } from '../lib/texts'

  /** Where what was said goes on to another day, or, with `hour`, goes on after a pause. */
  let { at, hour = false }: { at: number; hour?: boolean } = $props()

  const named = $derived.by(() => {
    const ago = daysBetween(at, roughNow())
    const said = ago === 0 ? t.today : ago === 1 ? t.yesterday : day.format(at)
    return said.charAt(0).toLocaleUpperCase(t.language) + said.slice(1) + (hour ? `, ${timeOfDay(at)}` : '')
  })
</script>

<p
  class={[
    'flex items-center justify-center gap-3 text-13 text-muted tabular-nums',
    hour ? 'font-medium' : 'before:h-px before:flex-1 before:bg-line after:h-px after:flex-1 after:bg-line',
  ]}
>
  {named}
</p>
