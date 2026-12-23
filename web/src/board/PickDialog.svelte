<script lang="ts">
  import { untrack } from 'svelte'
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import BotSelect from './BotSelect.svelte'

  type Props = { bots: Agent[]; submitLabel: string; onclose: () => void; onpick: (bot: Agent) => void }
  let { bots, submitLabel, onclose, onpick }: Props = $props()

  let chosen = $state(untrack(() => bots[0]?.id ?? ''))
</script>

<Dialog
  title={t.board.pickTitle}
  {submitLabel}
  {onclose}
  onsubmit={() => {
    const bot = bots.find((one) => one.id === chosen)
    if (bot) onpick(bot)
  }}
>
  <BotSelect {bots} bind:value={chosen} />
</Dialog>
