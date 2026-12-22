<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Notices, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'

  /** How often the server is asked whether the code was typed to the bot. */
  const ASK_AGAIN_MS = 2000

  type Props = { bot: Notices['bot']; onclose: () => void }
  let { bot, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Lives only while the dialog is open. */
  let token = $state('')
  const waiting = $derived(bot !== undefined && !bot.tied)

  $effect(() => {
    if (!waiting) return
    const timer = setInterval(() => void app.change({ type: 'settings' }).catch(() => {}), ASK_AGAIN_MS)
    return () => clearInterval(timer)
  })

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
      {#if bot.tied}
        <p>{t.notices.chatWith(bot.name)}</p>
      {:else}
        <div role="status">
          {#if bot.code}
            <p>{t.notices.sendCode(bot.name)}</p>
            <p class="text-28 font-semibold tracking-widest">{bot.code}</p>
          {:else}
            <p>{t.notices.codeGone}</p>
          {/if}
        </div>
        <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => void change({ type: 'newTelegramCode' })}>{t.notices.newCode}</Button>
      {/if}
    {/if}
    <p class="text-13 text-muted">{t.notices.shown}</p>
    {#if bot}
      <RemoveButton
        label={t.notices.disconnect}
        title={t.notices.disconnectTitle}
        text={t.notices.disconnectText}
        onremove={() => void change({ type: 'disconnectTelegram' })}
      />
    {/if}
  </div>
</Dialog>
