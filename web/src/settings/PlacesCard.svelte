<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { AppChat, ChatBot, Notices, NoticeWay, Trial } from '../lib/protocol'
  import { pushSupport, subscribePush, unsubscribePush } from '../lib/push'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Switch from '../ui/Switch.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import Tag from '../ui/Tag.svelte'
  import ChatBotDialog from './ChatBotDialog.svelte'
  import { botOf, chatNames } from './chats'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'
  import TelegramDialog from './TelegramDialog.svelte'
  import WhatsappDialog from './WhatsappDialog.svelte'

  let { notices }: { notices: Notices } = $props()

  /** A notice to try the channels with: it says where it arrived and, where it did not, why. */
  let trials = $state.raw<Trial[]>([])
  let sending = $state(false)
  const placeOf = ({ way, here }: Trial) => t.notices.places[way === 'push' ? (here ? 'here' : 'other') : way]

  async function test() {
    sending = true
    trials = []
    await asking.run(async () => (trials = await app.ask({ type: 'testNotices', language: window.language })))
    sending = false
  }

  const turnText = (on: boolean) => void asking.inTurn(['text', on], () => app.change({ type: 'setNoticeText', on }))
  const turnRemind = (on: boolean) => void asking.inTurn(['remind', on], () => app.change({ type: 'setRemindUnread', on }))

  const app = useApp()
  const asking = new Asking()

  let support = $state(pushSupport())
  type Chat = Exclude<NoticeWay, 'push'>
  let connecting = $state<Chat>()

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
    !one ? t.notices.notConnected : one.error ? t.notices.appErrors[one.error](chatNames[way]) : one.tied ? t.notices.chatWith(one.name) : t.notices.waitingChat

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
  {#snippet action()}
    <Button class="h-10 flex-none px-4 max-mid:h-11" inert={sending} onclick={() => void test()}>{sending ? t.notices.testing : t.notices.test}</Button>
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    <ItemRow title={t.notices.browser} detail={support === 'ready' ? t.notices.closedTab : t.notices[support]}>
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
  <!-- What goes in a notice is of the whole server. -->
  {#if app.owns}
    <SwitchLine name={t.notices.withText} help={t.notices.withTextNote} get={() => notices.withText} set={turnText} />
    {#if notices.bot?.tied}
      <SwitchLine name={t.notices.remind} help={t.notices.remindNote} get={() => notices.remindUnread} set={turnRemind} />
    {/if}
    <p class="text-13 text-muted">{t.notices.answerThere}</p>
  {/if}
  <!-- There before the answer, so that a screen reader hears it arrive. -->
  <div class="flex flex-col gap-1 text-13 empty:hidden" role="status">
    {#each trials as trial (trial)}
      <p class={trial.why ? 'text-red-ink' : 'text-muted'}>{trial.why ? t.notices.missed(placeOf(trial), t.notices.missedWhy[trial.why]) : t.notices.arrived(placeOf(trial))}</p>
    {/each}
  </div>
</SettingsCard>

{#if connecting === 'telegram'}
  <TelegramDialog {bot} link={notices.link} onclose={() => (connecting = undefined)} />
{:else if connecting === 'whatsapp'}
  <WhatsappDialog {number} onclose={() => (connecting = undefined)} />
{:else if connecting}
  <ChatBotDialog way={connecting} onclose={() => (connecting = undefined)} />
{/if}
