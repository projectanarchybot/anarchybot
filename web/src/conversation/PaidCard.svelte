<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { priceOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Receipt } from '../lib/protocol'
  import { browserHref } from '../lib/route'
  import { shortSite } from '../sites/kept.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  /** What a bot paid without asking, with the way to look at it and to take that leave back. */
  type Props = { conversationId: string; receipt: Receipt }
  let { conversationId, receipt }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let stopped = $state(false)

  const amount = (cents: number) => priceOf({ cents, currency: receipt.currency })
  const paid = $derived(t.payAlone.paid(amount(receipt.cents)))

  async function stop() {
    stopped = await asking.run(() => app.ask({ type: 'setPayAlone', agentId: receipt.agentId }))
  }
</script>

<section class="flex max-w-105 flex-col gap-3 rounded-[22px] bg-card p-4 ring-1 ring-line ring-inset" aria-label={paid}>
  <header class="flex items-center gap-3">
    <Bot agent={app.agent(receipt.agentId)} size={40} state="done" />
    <div class="min-w-0 flex-1">
      <h3 class="text-16 font-semibold">{paid}</h3>
      <p class="text-13 text-muted [overflow-wrap:anywhere]">{t.payAlone.receipt(receipt.what, shortSite(receipt.site), amount(receipt.left))}</p>
    </div>
  </header>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if app.participates}
    <div class="flex flex-wrap items-center gap-2">
      <Button class="h-11 flex-auto px-4" onclick={() => (location.hash = browserHref(conversationId))}>{t.payAlone.view}</Button>
      {#if stopped}
        <p class="flex-1 text-13 text-muted" role="status">{t.payAlone.off}</p>
      {:else}
        <Button look="quiet" class="h-11 flex-auto px-4" inert={asking.busy} onclick={() => void stop()}>{t.payAlone.stop}</Button>
      {/if}
    </div>
  {/if}
</section>
