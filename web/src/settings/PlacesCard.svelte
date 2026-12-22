<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Notices, Session } from '../lib/protocol'
  import { pushSupport, subscribePush, unsubscribePush } from '../lib/push'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import TelegramDialog from './TelegramDialog.svelte'

  type Props = { notices: Notices; sessions: Session[] }
  let { notices, sessions }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let support = $state(pushSupport())
  let connecting = $state(false)

  const here = $derived(sessions.find((session) => session.current)?.name ?? '')
  const bot = $derived(notices.bot)
  const botDetail = $derived(
    !bot ? t.notices.notConnected : bot.error ? t.notices.errors[bot.error] : bot.tied ? t.notices.chatWith(bot.name) : t.notices.waitingCode,
  )

  async function turn(on: boolean) {
    await asking.run(async () => {
      if (!on) {
        await app.change({ type: 'unsubscribe' })
        return unsubscribePush()
      }
      const subscription = await subscribePush(notices.pushKey)
      // The person may have just said no.
      support = pushSupport()
      if (subscription) await app.change({ type: 'subscribe', ...subscription, language: window.language })
    })
  }
</script>

<SettingsCard group="onde">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    <ItemRow title={t.notices.browser} detail={support === 'ready' ? here : t.notices[support]}>
      {#snippet end()}
        <Switch
          aria-label={t.notices.browser}
          disabled={support !== 'ready'}
          bind:checked={() => notices.subscribed && support === 'ready', (on) => void turn(on)}
        />
      {/snippet}
    </ItemRow>
    {#if app.owns}
      <ItemRow title="Telegram" detail={botDetail} wrong={bot?.error !== undefined} onopen={() => (connecting = true)}>
        {#snippet end()}
          {#if bot?.tied && !bot.error}
            <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
          {:else if !bot}
            <Button class="h-9 px-3.5 max-mid:h-11" onclick={() => (connecting = true)}>{t.notices.connect}</Button>
          {/if}
        {/snippet}
      </ItemRow>
    {/if}
  </ul>
  {#if app.owns}<p class="text-13 text-muted">{t.notices.answerThere}</p>{/if}
</SettingsCard>

{#if connecting}
  <TelegramDialog {bot} onclose={() => (connecting = false)} />
{/if}
