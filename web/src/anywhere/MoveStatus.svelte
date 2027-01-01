<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { ServerMove } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Meter from '../ui/Meter.svelte'

  /** How the move of this server stands, with what can be done about it. `address` is of the other. */
  type Props = { move: ServerMove; address?: string; busy: boolean; onback: () => void; onretry: () => void }
  let { move, address, busy, onback, onretry }: Props = $props()
</script>

<div class="flex flex-col gap-2 rounded-[18px] bg-field p-3.5 text-13">
  {#if move.phase === 'failed'}
    <Alert>{t.servers.problem[move.problem ?? 'broke']}</Alert>
  {:else}
    <p class="font-semibold wrap-anywhere" role="status">{t.servers[move.phase](move.label)}</p>
  {/if}
  {#if move.phase === 'sending'}
    <Meter value={move.bytes ? move.sent / move.bytes : 0} />
  {:else if move.phase === 'moved'}
    <p class="text-muted">{t.servers.staysThere}</p>
  {/if}
  <!-- Once it is all there the other is putting it in place, and working here too would make two of each bot. -->
  {#if move.phase !== 'starting'}
    <div class="flex flex-wrap justify-end gap-2">
      <Button class="h-11 px-4" look="quiet" disabled={busy} onclick={onback}>
        {move.phase === 'sending' ? t.cancel : move.phase === 'moved' ? t.servers.comeBack : t.close}
      </Button>
      {#if move.phase === 'failed'}
        <Button class="h-11 px-4" look="strong" onclick={onretry}>{t.servers.tryAgain}</Button>
      {:else if move.phase === 'moved' && address}
        <Button class="h-11 px-4" look="strong" onclick={() => location.assign(address)}>{t.servers.openThere(move.label)}</Button>
      {/if}
    </div>
  {/if}
</div>
