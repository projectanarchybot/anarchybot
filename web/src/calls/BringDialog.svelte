<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Modal from '../ui/Modal.svelte'
  import type { CallSession } from './session.svelte'

  /** Which bot comes into the call. It hears only what is said from then on. */
  type Props = { call: CallSession; bots: Agent[]; onclose: () => void }
  let { call, bots, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const titleId = $props.id()

  async function bring(bot: Agent) {
    if (await asking.run(() => call.invite(bot.id))) onclose()
  }
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  <DialogHeader title={t.call.bringTitle} id={titleId} {onclose} />
  <div class="flex min-h-0 flex-col gap-3 overflow-y-auto px-6 pb-6 max-mid:px-5">
    <ul class="flex flex-col gap-2">
      {#each bots as bot (bot.id)}
        <li class="flex items-center gap-3 py-1">
          <Bot agent={app.agent(bot.id)} size={40} />
          <p class="min-w-0 flex-1">
            <span class="block truncate font-semibold">{bot.name}</span>
            <span class="block truncate text-13 text-muted">{bot.role}</span>
          </p>
          <Button class="h-11 px-4.5" aria-label="{t.call.bring} {bot.name}" inert={asking.busy} onclick={() => void bring(bot)}>{t.call.bring}</Button>
        </li>
      {/each}
    </ul>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <p class="text-13 text-muted">{t.call.bringNote}</p>
  </div>
</Modal>
