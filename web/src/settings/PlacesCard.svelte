<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { AppChat, ChatBot, Notices, NoticeWay, Session } from '../lib/protocol'
  import { pushSupport, subscribePush, unsubscribePush } from '../lib/push'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import ChatBotDialog from './ChatBotDialog.svelte'
  import { botOf, chatNames } from './chats'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import TelegramDialog from './TelegramDialog.svelte'
  import TestNotice from './TestNotice.svelte'
  import WhatsappDialog from './WhatsappDialog.svelte'

  type Props = { notices: Notices; sessions: Session[] }
  let { notices, sessions }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let support = $state(pushSupport())
  type Chat = Exclude<NoticeWay, 'push'>
  let connecting = $state<Chat>()

  const here = $derived(sessions.find((session) => session.current)?.name ?? '')
  const bot = $derived(notices.bot)
  const botDetail = $derived(
    !bot ? t.notices.notConnected : bot.error ? t.notices.errors[bot.error] : bot.tied ? t.notices.chatWith(bot.name) : t.notices.waitingChat,
  )
  const number = $derived(notices.number)
  const numberDetail = $derived(
    !number
      ? t.notices.notConnected
      : number.error
        ? t.notices.numberErrors[number.error]
        : number.tied
          ? t.notices.chatWithNumber(number.number)
          : t.notices.waitingChat,
  )

  const botDetailOf = (way: AppChat, one: ChatBot | undefined) =>
    !one ? t.notices.notConnected : one.error ? t.notices.appErrors[one.error](chatNames[way]) : one.tied ? t.notices.chatWith(one.name) : t.notices.waitingCode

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

{#snippet chatRow(which: Chat, detail: string, link: { tied: boolean; error?: string } | undefined)}
  {const onopen = () => (connecting = which)}
  <ItemRow title={chatNames[which]} {detail} wrong={link?.error !== undefined} {onopen}>
    {#snippet start()}<BrandMark src={markOf(which)} other={{ icon: 'globe', tone: 'field' }} />{/snippet}
    {#snippet end()}
      {#if link?.tied && !link.error}
        <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
      {:else if !link}
        <Button class="h-9 px-3.5 max-mid:h-11" onclick={onopen}>{t.notices.connect}</Button>
      {/if}
    {/snippet}
  </ItemRow>
{/snippet}

<SettingsCard group="onde">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    <ItemRow title={t.notices.browser} detail={support === 'ready' ? here : t.notices[support]}>
      {#snippet start()}<IconTile icon="appWindow" tone="violet" />{/snippet}
      {#snippet end()}
        <Switch
          aria-label={t.notices.browser}
          disabled={support !== 'ready'}
          bind:checked={() => notices.subscribed && support === 'ready', (on) => void turn(on)}
        />
      {/snippet}
    </ItemRow>
    <!-- Whoever is not the owner sees what is already connected, to tie their own chat. -->
    {#if app.owns || bot}
      {@render chatRow('telegram', botDetail, bot)}
    {/if}
    {#if number || (app.owns && app.advanced)}
      {@render chatRow('whatsapp', numberDetail, number)}
    {/if}
    {#each ['slack', 'discord'] as const as way (way)}
      {const one = $derived(botOf(notices, way))}
      {#if one || (app.owns && app.advanced)}
        {@render chatRow(way, botDetailOf(way, one), one)}
      {/if}
    {/each}
  </ul>
  {#if app.owns}<p class="text-13 text-muted">{t.notices.answerThere}</p>{/if}
  <TestNotice />
</SettingsCard>

{#if connecting === 'telegram'}
  <TelegramDialog {bot} link={notices.link} onclose={() => (connecting = undefined)} />
{:else if connecting === 'whatsapp'}
  <WhatsappDialog {number} onclose={() => (connecting = undefined)} />
{:else if connecting}
  <ChatBotDialog way={connecting} onclose={() => (connecting = undefined)} />
{/if}
