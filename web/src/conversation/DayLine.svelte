<script lang="ts">
  import { roughNow } from '../lib/clock.svelte'
  import { day, daysBetween } from '../lib/format'
  import { t } from '../lib/texts'

  /** Where what was said goes on to another day. */
  let { at }: { at: number } = $props()

  const named = $derived.by(() => {
    const ago = daysBetween(at, roughNow())
    const said = ago === 0 ? t.today : ago === 1 ? t.yesterday : day.format(at)
    return said.charAt(0).toLocaleUpperCase(t.language) + said.slice(1)
  })
</script>

<p class="flex items-center gap-3 text-13 text-muted tabular-nums before:h-px before:flex-1 before:bg-line after:h-px after:flex-1 after:bg-line">{named}</p>
