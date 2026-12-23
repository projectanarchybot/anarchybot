<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { BlockBody, LivePage } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { askBot, everyDay } from './ask'

  type Props = { page: LivePage; button: Extract<BlockBody, { kind: 'button' }>; onclose: () => void }
  let { page, button, onclose }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  const agent = $derived(app.agent(page.agentId))
  const at = $derived(button.at ?? '07:00')
  /** As a clock is read, without the zero ahead of the hour. */
  const read = $derived(at.replace(/^0/, ''))
  let daily = $state(false)

  async function confirm() {
    if (daily && !(await doing.run(() => everyDay(app, page, button.ask, at)))) return
    // Before closing, after which there is no button to read.
    askBot(app, page, button.ask)
    onclose()
  }
</script>

<!-- What a button is going to do is said before it does it. It asks the bot, and approves nothing. -->
<Dialog title={button.question ?? `${button.label}?`} submitLabel={button.label.split(' ')[0]!} busy={doing.busy} {onclose} onsubmit={confirm}>
  <div class="flex flex-col gap-3">
    <div class="flex items-center gap-3 rounded-[18px] bg-field px-3.5 py-3">
      <Bot {agent} size={36} state="listening" still />
      <p class="min-w-0 flex-1">
        <span class="block font-semibold break-words">{button.does}</span>
        {#if button.minutes}<span class="block text-13 text-muted">{t.livePages.takes(button.minutes)}</span>{/if}
      </p>
    </div>
    <SwitchLine largerHelp name={t.livePages.daily(read)} help={t.livePages.becomes(agent.name)} get={() => daily} set={(on) => (daily = on)} />
    {#if doing.failure}<Alert>{doing.failure}</Alert>{/if}
  </div>
</Dialog>
