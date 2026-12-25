<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { priceOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { PayChoice } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Switch from '../ui/Switch.svelte'
  import PayAloneDialog from './PayAloneDialog.svelte'

  /** Whether one bot pays without asking, and up to where. */
  let { agentId }: { agentId: string } = $props()

  const app = useApp()
  const asking = new Asking()

  /** Until the server says it, nothing is claimed of whether it is on. */
  let told = $state.raw<{ choice?: PayChoice | null }>()
  const choice = $derived(told?.choice ?? undefined)
  let editing = $state(false)

  const load = async () => {
    told = await app.ask({ type: 'payAlone', agentId })
  }
  void asking.run(load)

  const amount = (cents: number) => priceOf({ cents, currency: choice!.currency })

  /** The switch shows off while the server is asked, and on again if it could not be done. */
  let turningOff = $state(false)
  async function turnOff() {
    turningOff = true
    await asking.run(async () => {
      await app.ask({ type: 'setPayAlone', agentId })
      await load()
    })
    turningOff = false
  }
</script>

<div class="flex items-center gap-3">
  <IconTile icon="wallet" tone="green" />
  <div class="min-w-0 flex-1">
    <p class="leading-5 font-semibold">{t.payAlone.title}</p>
    <p class="text-13 text-muted">
      {#if choice}{t.payAlone.upTo(amount(choice.eachLimit), amount(choice.dayLimit))}{:else if told}{t.payAlone.off}{:else}&nbsp;{/if}
    </p>
  </div>
  <div class="flex flex-none items-center gap-2.5">
    <Button class="h-11 px-4" inert={!told} onclick={() => (editing = true)}>{t.payAlone.change}</Button>
    {#if choice}<Switch aria-label={t.payAlone.title} bind:checked={() => !turningOff, () => void turnOff()} />{/if}
  </div>
</div>
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}

{#if editing}
  <PayAloneDialog {agentId} {choice} onclose={() => (editing = false)} onsaved={() => void asking.run(load)} />
{/if}
