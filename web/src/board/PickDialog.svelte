<script lang="ts">
  import { untrack } from 'svelte'
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import BotSelect from './BotSelect.svelte'

  /** `onpick` is given no bot when whoever is free takes it. */
  type Props = { bots: Agent[]; submitLabel: string; onclose: () => void; onpick: (bot: Agent | undefined) => void }
  let { bots, submitLabel, onclose, onpick }: Props = $props()

  let chosen = $state(untrack(() => bots[0]?.id ?? ''))
</script>

<Dialog
  title={t.board.pickTitle}
  {submitLabel}
  {onclose}
  onsubmit={() => onpick(bots.find((one) => one.id === chosen))}
>
  <BotSelect {bots} bind:value={chosen} none={t.board.free} />
</Dialog>
