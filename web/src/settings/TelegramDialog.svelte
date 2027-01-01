<script lang="ts">
  import { onMount } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Notices, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import TelegramGroups from '../ties/TelegramGroups.svelte'
  import ChatTie from './ChatTie.svelte'
  import { askingAgain } from './chats'

  /** Where Telegram deletes a bot: there is no other way to do it. */
  const DELETE_THERE = 'https://t.me/BotFather?start=deletebot'

  type Props = { bot: Notices['bot']; link: Notices['link']; onclose: () => void }
  let { bot, link, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Lives only while the dialog is open. */
  let token = $state('')
  /** The bot that was just disconnected here, which Telegram still has. */
  let removed = $state<string>()
  /** A bot made by hand: the way where one touch is not offered, and a choice where it is. */
  const byHand = $derived(!bot && app.advanced)
  const typed = $derived(byHand && token.trim() !== '')
  /** One touch is offered and there is no link to open: asking for one is what is left to do. */
  const toPrepare = $derived(!bot && !!link && !link.phone)
  const submitLabel = $derived.by(() => {
    if (typed || (byHand && !link)) return t.notices.connect
    if (toPrepare) return link?.failed ? t.notices.linkAgain : t.notices.linkTelegram
    return t.close
  })

  const change = (question: SettingsQuestion) => asking.run(() => app.change(question))
  const prepare = () => change({ type: 'linkTelegram', language: window.language })

  /** The link is asked for at once, so that one touch opens Telegram. */
  onMount(() => {
    if (toPrepare) void prepare()
  })

  // The bot is made in Telegram: this screen turns by itself when the server has it.
  $effect(() => {
    if (!bot && link?.phone) return askingAgain(app)
  })

  async function submit() {
    if (typed) {
      if (await change({ type: 'connectTelegram', token: token.trim(), language: window.language })) token = ''
    } else if (toPrepare) await prepare()
    // With a link on screen the button says "close", also where a key may be typed.
    else if (!byHand || link) onclose()
  }

  async function disconnect() {
    const name = bot?.name
    if (await change({ type: 'disconnectTelegram' })) removed = name
  }
</script>

{#snippet chat(phone: NonNullable<NonNullable<Notices['link']>['phone']>, label: string)}
  <div class="flex flex-col items-center gap-3">
    <!-- On a phone the picture would be read by the same screen: the link opens the chat there. -->
    {#if !narrow.current}
      <svg class="size-44 rounded-2xl bg-white text-[#101214]" viewBox="-2 -2 {phone.side + 4} {phone.side + 4}" role="img" aria-label={t.chatPicture.label}>
        <path d={phone.path} fill="currentColor" shape-rendering="crispEdges" />
      </svg>
      <p class="text-13 text-muted">{t.chatPicture.help}</p>
    {/if}
    <a class="finger flex h-11 items-center rounded-full surface px-4.5 font-medium" href={phone.open} target="_blank" rel="noreferrer">{label}</a>
  </div>
{/snippet}

<Dialog title="Telegram" {submitLabel} busy={asking.busy} {onclose} onsubmit={() => void submit()}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !bot}
      {#if removed}
        <div class="flex flex-col items-center gap-3" role="status">
          <p>{t.notices.deleteBot(removed)}</p>
          <a class="finger flex h-11 items-center rounded-full surface px-4.5 font-medium" href={DELETE_THERE} target="_blank" rel="noreferrer">{t.notices.deleteThere}</a>
        </div>
      {/if}
      {#if link}
        {#if link.failed}<Alert>{t.notices.linkFailed[link.failed]}</Alert>{/if}
        {#if link.phone}
          {@render chat(link.phone, t.notices.linkTelegram)}
          <p role="status">{t.notices.linkSteps}</p>
        {/if}
        <p class="text-13 text-muted">{t.notices.linkTrust}</p>
      {:else if !app.advanced}
        <p>{t.notices.linkNotYet}</p>
      {/if}
      {#if byHand}
        {#if link}<p class="font-medium">{t.notices.ownBot}</p>{/if}
        <p class="text-13 text-muted">{t.notices.tokenHelp}</p>
        <Field label={t.notices.token}>
          {#snippet children(field)}
            <SecretInput {field} bind:value={token} />
          {/snippet}
        </Field>
      {/if}
    {:else}
      {#if bot.error}<Alert>{t.notices.errors[bot.error]}</Alert>{/if}
      {#if bot.phone}{@render chat(bot.phone, t.chatPicture.open)}{/if}
      <ChatTie
        way="telegram"
        tied={bot.tied}
        code={bot.code}
        open={bot.phone && { href: bot.phone.open, label: t.chatPicture.open }}
        chatting={t.notices.chatWith(bot.name)}
        sending={t.notices.sendCode(bot.name)}
        change={(question) => void change(question)}
      />
      <TelegramGroups bot={bot.name} />
    {/if}
    <p class="text-13 text-muted">{t.notices.shown}</p>
    {#if bot && app.owns}
      <RemoveButton label={t.notices.disconnect} title={t.notices.disconnectTitle} text={t.notices.disconnectText} onremove={() => void disconnect()} />
    {/if}
  </div>
</Dialog>
