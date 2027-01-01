<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { CallAddress } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Command from '../ui/Command.svelte'

  type Props = { address: CallAddress }
  let { address }: Props = $props()

  const app = useApp()
  const example = $derived(`curl -X POST ${address.url} -H 'Authorization: Bearer ${address.secret}' -d 'hello'`)
  /** A command is of whoever has everything shown. */
  const shown = $derived([
    [t.routinesPage.address, address.url],
    [t.routinesPage.secret, address.secret],
    ...(app.advanced ? [[t.routinesPage.example, example]] : []),
  ])
</script>

<!-- What is only shown once. -->
<div class="flex flex-col gap-2 rounded-2xl border border-line bg-card p-3.5">
  <p class="text-13 font-medium text-orange-ink" role="status">{t.routinesPage.shownOnce}</p>
  {#each shown as [label, text] (label)}
    <div class="flex flex-col gap-1">
      <span class="text-13 text-muted">{label}</span>
      <Command command={text ?? ''} />
    </div>
  {/each}
</div>
