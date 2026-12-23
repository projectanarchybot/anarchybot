<script lang="ts">
  import { roughNow } from '../lib/clock.svelte'
  import { writtenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Call } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { call: Call; open: boolean; ontoggle: () => void }
  let { call, open, ontoggle }: Props = $props()

  const minutes = $derived(Math.round((call.endedAt - call.startedAt) / 60_000))
  const title = $derived(minutes < 1 ? t.call.short : t.call.length(minutes))
</script>

<section class="flex w-full flex-col gap-3 rounded-[22px] surface p-4" aria-label={title}>
  <div class="flex items-center gap-3">
    <IconTile icon={more.phone} tone="violet" size={40} />
    <div class="min-w-0">
      <h3 class="text-16 font-semibold">{title}</h3>
      <p class="text-13 text-muted">{writtenAt(call.startedAt, roughNow(), false)}</p>
    </div>
  </div>
  {#if call.summary}<p class="text-15 leading-[22px] [overflow-wrap:anywhere]">{call.summary}</p>{/if}
  {#if call.arranged}
    <ul>
      {#each call.arranged as one, index (index)}
        <li class="flex min-h-8 items-center gap-2.5">
          <span class="flex size-6 flex-none items-center justify-center rounded-full bg-green-soft text-green-ink"><Icon name="check" size={14} /></span>
          <span class="min-w-0 [overflow-wrap:anywhere]">{one}</span>
        </li>
      {/each}
    </ul>
  {/if}
  <Button class="h-11 w-full" aria-expanded={open} onclick={ontoggle}>{open ? t.call.hideSaid : t.call.seeSaid}</Button>
</section>
