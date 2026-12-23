<script lang="ts">
  import SwitchDialog from './SwitchDialog.svelte'
  import type { Switching } from './switching.svelte'
  import TroubleDialog from './TroubleDialog.svelte'

  type Props = { switching: Switching }
  let { switching }: Props = $props()

  const places = $derived(switching.places)
</script>

<!-- What is asked before an address is turned on or off, and what keeps it off. -->
{#if switching.open === 'on' || switching.open === 'off'}
  <SwitchDialog
    on={switching.open === 'on'}
    of={switching.which}
    name={switching.which === 'house' ? places?.network?.address : places?.private.name}
    busy={switching.asking.busy}
    failure={switching.asking.failure}
    onclose={switching.close}
    onconfirm={(code) => void switching.change(switching.open === 'on', code)}
  />
{:else if switching.open === 'trouble' && places?.private.trouble}
  <TroubleDialog trouble={places.private.trouble} busy={switching.asking.busy} onclose={switching.close} onretry={() => void switching.retry()} />
{/if}
