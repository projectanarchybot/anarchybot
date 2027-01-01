<script lang="ts">
  import { untrack, type Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { AppChat, SettingsQuestion } from '../lib/protocol'
  import { Registering } from '../shop/registering.svelte'
  import RegistrationFields from '../shop/RegistrationFields.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import ChatNumber from './ChatNumber.svelte'
  import ChatTied from './ChatTied.svelte'
  import { botOf, chatNames } from './chats'

  /** The bot of Slack or of Discord: registered once by who runs the house, then tied by each person. */
  type Props = {
    way: AppChat
    /** What the store says of it, above the rest. */
    head?: Snippet
    onclose: () => void
  }
  let { way, head, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  // The dialog is of one chat from the start to the end.
  const name = untrack(() => chatNames[way])
  const form = new Registering(
    app,
    untrack(() => (way === 'slack' ? 'slackChat' : 'discord')),
  )

  const bot = $derived(app.settings && botOf(app.settings.notices, way))
  /** Once it is linked there is nothing to submit: only the way out is left. */
  const primary = $derived(bot ? undefined : form.action)

  const change = (question: SettingsQuestion) => asking.run(() => app.change(question))

  /** Whether the chat was still to be tied at some time in this window. */
  let untied = $state(false)
  $effect.pre(() => {
    if (bot && !bot.tied) untied = true
  })
</script>

<Dialog title={name} width={420} submitLabel={primary?.label} cancelLabel={bot && t.close} busy={asking.busy || form.asking.busy} {onclose} onsubmit={() => primary?.run()}>
  <div class="flex flex-col gap-4">
    {@render head?.()}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if bot}
      {#if bot.error}<Alert>{t.notices.appErrors[bot.error](name)}</Alert>{/if}
      {#if bot.tied}
        <ChatTied {way} chatting={t.notices.chatWith(bot.name)} {change} arrived={untied} />
      {:else}
        <ChatNumber {way} {bot} {change} />
      {/if}
      {#if form.words}<p class="text-13 text-muted">{form.words.chatNote}</p>{/if}
      <p class="text-13 text-muted">{t.notices.appShown(name)}</p>
      {#if app.manages}<RegistrationFields {form} {name} />{/if}
    {:else}
      {#if form.words && !form.registered}<p class="font-medium text-muted" role="status">{form.words.missing}</p>{/if}
      <RegistrationFields {form} {name} />
    {/if}
  </div>
</Dialog>
