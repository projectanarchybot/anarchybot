<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { AppChat, ChatBot, Notices, NoticeWay, Trial } from '../lib/protocol'
  import { pushSupport, subscribePush, unsubscribePush } from '../lib/push'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import ChatBotDialog from './ChatBotDialog.svelte'
  import { botOf, chatNames } from './chats'
  import SwitchRow from './general/SwitchRow.svelte'
  import ItemRow from './ItemRow.svelte'
  import OtherAppRow from './OtherAppRow.svelte'
  import RowsCard from './RowsCard.svelte'
  import TelegramDialog from './TelegramDialog.svelte'
  import type { NoticeTrial } from './trial.svelte'
  import TrialButton from './TrialButton.svelte'
  import WhatsappDialog from './WhatsappDialog.svelte'

  let { notices, trial }: { notices: Notices; trial: NoticeTrial } = $props()

  const placeOf = ({ way, here }: Trial) => t.notices.places[way === 'push' ? (here ? 'here' : 'other') : way]

  const turnText = (on: boolean) => void asking.inTurn(['text', on], () => app.change({ type: 'setNoticeText', on }))
  const turnRemind = (on: boolean) => void asking.inTurn(['remind', on], () => app.change({ type: 'setRemindUnread', on }))

  const app = useApp()
  const asking = new Asking()

  let support = $state(pushSupport())
  /** Whether this browser is told of anything. */
  const heard = $derived(notices.subscribed && support === 'ready')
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

<!-- A phone opens a channel by its whole row, which says in two words how it stands. -->
{#snippet chatRow(which: Chat, detail: string, link: { tied: boolean; error?: string } | undefined)}
  {const onopen = () => (connecting = which)}
  {const short = $derived(link?.tied && !link.error ? t.models.connected : detail)}
  <ItemRow title={chatNames[which]} detail={narrow.current ? short : detail} wrong={link?.error !== undefined} wrap {onopen}>
    {#snippet start()}<BrandMark src={markOf(which)} other={{ icon: 'globe', tone: 'field' }} />{/snippet}
    {#snippet end()}
      {#if narrow.current}
        <Icon name={more.chevronRight} size={18} class="flex-none text-muted" />
      {:else if link?.tied && !link.error}
        <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.models.connected}</Tag>
      {:else if !link}
        <Button class="h-11 flex-none px-4" onclick={onopen}>{t.notices.connect}</Button>
      {/if}
    {/snippet}
  </ItemRow>
{/snippet}

<RowsCard name="onde" title={t.settingsPage.groups.onde}>
  {#snippet action()}
    {#if !narrow.current}<TrialButton {trial} />{/if}
  {/snippet}
  {#if asking.failure ?? trial.failure}<li class="py-2"><Alert>{asking.failure ?? trial.failure}</Alert></li>{/if}
  <ItemRow
    title={narrow.current ? t.notices.thisPhone : t.notices.browser}
    detail={support !== 'ready' ? t.notices[support] : narrow.current && heard ? t.notices.on : t.notices.closedTab}
    wrap
    wholeTitle
  >
    {#snippet end()}
      <Switch aria-label={narrow.current ? t.notices.thisPhone : t.notices.browser} disabled={support !== 'ready'} bind:checked={() => heard, (on) => void turn(on)} />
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
  <!-- What goes in a notice is of the whole server. -->
  {#if app.owns}
    <SwitchRow title={t.notices.withText} help={t.notices.withTextNote} on={notices.withText} set={turnText} />
    {#if notices.bot?.tied}
      <SwitchRow title={t.notices.remind} help={t.notices.remindNote} on={notices.remindUnread} set={turnRemind} />
    {/if}
  {/if}
  {#if app.participates}<OtherAppRow />{/if}
  {#snippet after()}
    <!-- There before the answer, so that a screen reader hears it arrive. -->
    <div class="flex flex-col gap-1 pb-3 text-13 empty:hidden" role="status">
      {#each trial.trials as one (one)}
        <p class={one.why ? 'text-red-ink' : 'text-muted'}>{one.why ? t.notices.missed(placeOf(one), t.notices.missedWhy[one.why]) : t.notices.arrived(placeOf(one))}</p>
      {/each}
    </div>
  {/snippet}
</RowsCard>

{#if connecting === 'telegram'}
  <TelegramDialog {bot} link={notices.link} onclose={() => (connecting = undefined)} />
{:else if connecting === 'whatsapp'}
  <WhatsappDialog {number} onclose={() => (connecting = undefined)} />
{:else if connecting}
  <ChatBotDialog way={connecting} onclose={() => (connecting = undefined)} />
{/if}
