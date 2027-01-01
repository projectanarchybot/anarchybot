<script lang="ts">
  import SwitchDialog from '../../anywhere/SwitchDialog.svelte'
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import type { Upkeep } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Switch from '../../ui/Switch.svelte'

  /** Starting with the computer, or keeping it awake: both change it, and are confirmed alike. */
  type Props = { of: 'computer' | 'awake'; upkeep: Upkeep; label: string; onchange: (upkeep: Upkeep) => void }
  let { of, upkeep, label, onchange }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** What is being confirmed. */
  let turning = $state<boolean>()

  /** As it is, which for the sleep may not be as it was asked: one the system refused is off. */
  const checked = $derived(of === 'computer' ? upkeep.autostart === true : upkeep.awake === 'held' || upkeep.awake === 'battery')

  async function turn(on: boolean) {
    const type = of === 'computer' ? 'setAutostart' : 'setAwake'
    await asking.run(async () => onchange(await app.ask({ type, on })))
  }

  /** What opens or starts something waits for a yes; the switch ends where the server says. */
  function press(event: MouseEvent & { currentTarget: HTMLInputElement }) {
    const input = event.currentTarget
    const on = !checked
    asking.failure = undefined
    if (on || upkeep.needsCode) {
      event.preventDefault()
      turning = on
    } else {
      // Not undone after all: an answer that comes before the click is over would be lost.
      void turn(false).then(() => (input.checked = checked))
    }
  }
</script>

<Switch aria-label={label} {checked} onclick={press} />
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{#if turning !== undefined}
  <SwitchDialog on={turning} {of} onclose={() => (turning = undefined)} />
{/if}
