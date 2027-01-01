<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Notices, SettingsQuestion } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import ChatTie from './ChatTie.svelte'

  type Props = { number: Notices['number']; onclose: () => void }
  let { number, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  /** Live only while the dialog is open. */
  let phoneId = $state('')
  let token = $state('')
  let secret = $state('')

  /** WhatsApp takes the number as digits alone. */
  const chatOf = (number: string, code: string) => `https://wa.me/${number.replace(/\D/g, '')}?text=${encodeURIComponent(code)}`

  const change = (question: SettingsQuestion) => asking.run(() => app.change(question))

  async function submit() {
    if (number) return onclose()
    const given = { phoneId: phoneId.trim(), token: token.trim(), secret: secret.trim() }
    if (given.phoneId === '' || given.token === '' || given.secret === '') return
    if (await change({ type: 'connectWhatsapp', ...given, language: window.language })) token = secret = ''
  }
</script>

<Dialog title="WhatsApp" submitLabel={number ? t.close : t.notices.connect} busy={asking.busy} {onclose} onsubmit={() => void submit()}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !number}
      <p class="text-13 text-muted">{t.notices.numberHelp}</p>
      <Field label={t.notices.phoneId}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" inputmode="numeric" autocomplete="off" required {...field} bind:value={phoneId} />
        {/snippet}
      </Field>
      <Field label={t.notices.accessKey}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={token} />
        {/snippet}
      </Field>
      <Field label={t.notices.appSecret}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={secret} />
        {/snippet}
      </Field>
    {:else}
      {#if number.error}<Alert>{t.notices.numberErrors[number.error]}</Alert>{/if}
      <ChatTie
        way="whatsapp"
        tied={number.tied}
        code={number.code}
        open={number.code ? { href: chatOf(number.number, number.code), label: t.notices.openWhatsapp } : undefined}
        chatting={t.notices.chatWithNumber(number.number)}
        change={(question) => void change(question)}
      />
      {#if number.setup}
        {#if number.setup.address}
          <p class="text-13 text-muted">{t.notices.webhookHelp}</p>
          <Command command={number.setup.address} label={t.notices.copyAddress} />
          <Command command={number.setup.check} label={t.notices.copyCheck} />
        {:else}
          <Alert>{t.notices.noAddress}</Alert>
        {/if}
        <p class="text-13 text-muted">{t.notices.templatesHelp}</p>
        {#each number.setup.templates as template (template.name)}
          <Command command={template.name} label={t.notices.copyName} />
          <Command command={template.text} label={t.notices.copyText} />
        {/each}
      {/if}
    {/if}
    <p class="text-13 text-muted">{t.notices.shownWhatsapp}</p>
    {#if number && app.owns}
      <RemoveButton
        label={t.notices.disconnect}
        title={t.notices.disconnectNumberTitle}
        text={t.notices.disconnectNumberText}
        onremove={() => void change({ type: 'disconnectWhatsapp' })}
      />
    {/if}
  </div>
</Dialog>
