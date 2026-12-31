<script lang="ts">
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

  type Props = { bot: Notices['bot']; onclose: () => void }
  let { bot, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Lives only while the dialog is open. */
  let token = $state('')

  const change = (question: SettingsQuestion) => asking.run(() => app.change(question))

  async function submit() {
    if (bot) return onclose()
    const given = token.trim()
    if (given !== '' && (await change({ type: 'connectTelegram', token: given, language: window.language }))) token = ''
  }
</script>

<Dialog title="Telegram" submitLabel={bot ? t.close : t.notices.connect} busy={asking.busy} {onclose} onsubmit={() => void submit()}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !bot}
      <p class="text-13 text-muted">{t.notices.tokenHelp}</p>
      <Field label={t.notices.token}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={token} />
        {/snippet}
      </Field>
    {:else}
      {#if bot.error}<Alert>{t.notices.errors[bot.error]}</Alert>{/if}
      {#if bot.phone}
        <div class="flex flex-col items-center gap-3">
          <!-- On a phone the picture would be read by the same screen: the link opens the chat there. -->
          {#if !narrow.current}
            <svg class="size-44 rounded-2xl bg-white text-[#101214]" viewBox="-2 -2 {bot.phone.side + 4} {bot.phone.side + 4}" role="img" aria-label={t.chatPicture.label}>
              <path d={bot.phone.path} fill="currentColor" shape-rendering="crispEdges" />
            </svg>
            <p class="text-13 text-muted">{t.chatPicture.help}</p>
          {/if}
          <a class="finger flex h-11 items-center rounded-full surface px-4.5 font-medium" href={bot.phone.open} target="_blank" rel="noreferrer">{t.chatPicture.open}</a>
        </div>
      {/if}
      <ChatTie
        way="telegram"
        tied={bot.tied}
        code={bot.code}
        chatting={t.notices.chatWith(bot.name)}
        sending={t.notices.sendCode(bot.name)}
        change={(question) => void change(question)}
      />
      <TelegramGroups bot={bot.name} />
    {/if}
    <p class="text-13 text-muted">{t.notices.shown}</p>
    {#if bot && app.owns}
      <RemoveButton
        label={t.notices.disconnect}
        title={t.notices.disconnectTitle}
        text={t.notices.disconnectText}
        onremove={() => void change({ type: 'disconnectTelegram' })}
      />
    {/if}
  </div>
</Dialog>
