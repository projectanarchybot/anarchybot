<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { KeptQuestion } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import { kept } from './kept.svelte'
  import TextField from './TextField.svelte'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  const card = $derived(kept.now?.card)
  /** Lives only while the dialog is open: a card kept is never shown again. */
  let number = $state('')
  let holder = $state(untrack(() => kept.now?.card?.holder ?? ''))
  let expiry = $state(untrack(() => kept.now?.card?.expiry ?? ''))

  async function change(question: KeptQuestion) {
    if (await asking.run(() => kept.change(app, question))) onclose()
  }

  const save = () => void change({ type: 'putCard', number: number.replace(/[\s-]/g, ''), holder, expiry: expiry.trim() })
</script>

<Dialog title={t.sites.card} submitLabel={t.sites.keepIt} width={420} busy={asking.busy} {onclose} onsubmit={save}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Field label={t.sites.cardNumber}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={number} inputmode="numeric" maxlength={23} required />
      {/snippet}
    </Field>
    <TextField label={t.sites.holder} bind:value={holder} maxlength={80} required />
    <TextField label={t.sites.expiry} bind:value={expiry} inputmode="numeric" maxlength={5} placeholder="08/29" required />
    {#if card}
      <RemoveButton
        class="h-10 self-start px-4.5 max-mid:h-11"
        label={t.sites.forgetCard}
        title={t.sites.forgetCardTitle}
        text={t.sites.forgetCardText}
        onremove={() => void change({ type: 'removeCard' })}
      />
    {/if}
  </div>
</Dialog>
