<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { NetworkTrouble } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Window from '../ui/Window.svelte'
  import Steps from './Steps.svelte'

  type Props = { trouble: NetworkTrouble; busy: boolean; onclose: () => void; onretry: () => void }
  let { trouble, busy, onclose, onretry }: Props = $props()

  /** The line that fixes it or shows what is there, as the documentation of Tailscale says. */
  const LINES: Partial<Record<NetworkTrouble, string>> = {
    denied: 'sudo tailscale set --operator=$USER',
    taken: 'tailscale serve status',
  }
</script>

<Window title={trouble === 'missing' ? t.places.missingTitle : t.places.trouble[trouble].row} {onclose} onsubmit={() => !busy && onretry()}>
  {#if trouble === 'missing'}
    <div class="flex flex-col gap-3">
      <p class="text-15 leading-[22px] text-muted">{t.places.missingText}</p>
      <Steps steps={t.places.missingSteps} />
    </div>
  {:else}
    <p class="text-15 leading-[22px] text-muted">{t.places.trouble[trouble].what}</p>
    {#if LINES[trouble]}<Command command={LINES[trouble]} />{/if}
  {/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
    <Button look="strong" type="submit" aria-busy={busy}>{trouble === 'missing' ? t.places.installed : t.places.retry}</Button>
  {/snippet}
</Window>
