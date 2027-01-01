<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Connector, SignInNext } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Command from '../ui/Command.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import StoppedField from './StoppedField.svelte'

  type Props = { connector: Connector; onclose: () => void }
  let { connector, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let next = $state.raw<SignInNext>()
  let stopped = $state('')
  let clientId = $state('')
  let secret = $state('')

  const typing = $derived(next !== undefined && 'redirect' in next)
  /** An application registered by hand at the service is of whoever has everything shown. */
  const closed = $derived(typing && !app.advanced)
  const submitLabel = $derived(closed ? undefined : typing ? t.form.save : stopped.trim() === '' ? t.connectors.open : t.connectors.finish)

  async function begin(client?: { id: string; secret?: string }) {
    await asking.run(async () => (next = await app.ask({ type: 'signIn', id: untrack(() => connector.id), client })))
  }
  void begin()

  function submit() {
    if (!next) return void begin()
    if ('redirect' in next) {
      if (clientId.trim() !== '') void begin({ id: clientId.trim(), secret: secret || undefined })
      return
    }
    const address = stopped.trim()
    // The click that submits is what lets the browser open a tab.
    if (address === '') window.open(next.path, '_blank', 'noopener')
    else void asking.run(() => app.change({ type: 'finishSignIn', address }))
  }
</script>

<!-- Where the person goes to sign in, shown before they go, and what to do when the way back fails. -->
<Dialog title={t.connectors.signInTitle(connector.name)} {submitLabel} cancelLabel={closed ? t.close : undefined} busy={asking.busy} {onclose} onsubmit={submit}>
  <div class="flex flex-col gap-4">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !next}
      {#if asking.busy}<Spinner label={t.connectors.signingIn} />{/if}
    {:else if closed}
      <p class="text-muted">{t.connectors.notByItself}</p>
    {:else if 'redirect' in next}
      <p class="text-muted">{t.connectors.registerByHand}</p>
      <Command command={next.redirect} />
      <Field label={t.connectors.clientId}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" autocomplete="off" required spellcheck="false" {...field} bind:value={clientId} />
        {/snippet}
      </Field>
      <Field label={t.connectors.clientSecret}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={secret} placeholder={t.connectors.optional} />
        {/snippet}
      </Field>
    {:else}
      <p>{t.connectors.goingTo(next.host)}</p>
      <StoppedField bind:value={stopped} />
    {/if}
  </div>
</Dialog>
