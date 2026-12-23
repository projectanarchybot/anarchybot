<script lang="ts">
  import SwitchDialog from '../anywhere/SwitchDialog.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Upkeep } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Switch from '../ui/Switch.svelte'

  type Props = { upkeep: Upkeep; label: string; onchange: (upkeep: Upkeep) => void }
  let { upkeep, label, onchange }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** What the code is being asked for. */
  let turning = $state<boolean>()

  async function turn(on: boolean, code?: string) {
    const done = await asking.run(async () => onchange(await app.ask({ type: 'setAutostart', on, ...(code !== undefined && { code }) })))
    if (done) turning = undefined
  }

  /** The switch only moves once it is done: turning it on waits for the code. */
  function press(event: MouseEvent) {
    event.preventDefault()
    const on = !upkeep.autostart
    asking.failure = undefined
    if (on || upkeep.needsCode) turning = on
    else void turn(false)
  }
</script>

<Switch aria-label={label} checked={upkeep.autostart === true} onclick={press} />
{#if asking.failure && turning === undefined}<Alert>{asking.failure}</Alert>{/if}
{#if turning !== undefined}
  <SwitchDialog
    on={turning}
    of="computer"
    busy={asking.busy}
    failure={asking.failure}
    onclose={() => (turning = undefined)}
    onconfirm={(code) => void turn(turning === true, code)}
  />
{/if}
