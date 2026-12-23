<script lang="ts">
  import type { BotSource, FileProblem } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import PickButton from './PickButton.svelte'
  import Receive from './Receive.svelte'

  /** `elsewhere` offers the folder of another program too. */
  type Props = { elsewhere?: boolean; ondone?: () => void }
  let { elsewhere = false, ondone }: Props = $props()

  let picked = $state.raw<{ read: BotSource[] | FileProblem; folder: boolean }>()
</script>

<!-- The ways in for what comes in a file, and what follows once it is picked. -->
<div class="flex flex-wrap gap-2">
  <PickButton label={t.sharing.haveFile} onpicked={(read) => (picked = { read, folder: false })} />
  {#if elsewhere}<PickButton folder label={t.sharing.fromElsewhere} onpicked={(read) => (picked = { read, folder: true })} />{/if}
</div>
{#if picked}
  {#key picked}
    <Receive
      picked={picked.read}
      folder={picked.folder}
      onclose={() => (picked = undefined)}
      ondone={() => {
        picked = undefined
        ondone?.()
      }}
    />
  {/key}
{/if}
