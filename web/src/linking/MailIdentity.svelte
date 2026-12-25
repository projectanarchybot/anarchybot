<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { MailAccount } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Select from '../ui/Select.svelte'
  import Input from './Input.svelte'

  /** The signature of an account and the address it sends from. */
  let { account, onclose }: { account: MailAccount; onclose: () => void } = $props()

  const app = useApp()
  const saving = new Asking()

  const was = untrack(() => account)
  let signature = $state(was.signature)
  let other = $state(was.otherAddress)
  let useOther = $state(was.useOther)

  async function save() {
    const asked = { type: 'saveMailIdentity', id: was.id, signature, other: other.trim(), useOther } as const
    if (await saving.run(() => app.ask(asked))) onclose()
  }
</script>

<Dialog title={t.linking.identityOf(account.name)} submitLabel={t.form.save} busy={saving.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-4">
    <Field label={t.linking.signature}>
      {#snippet children(field)}
        <textarea class="control min-h-24 py-3 text-16" maxlength="1000" {...field} bind:value={signature}></textarea>
      {/snippet}
    </Field>
    <Input label={t.linking.otherAddress} bind:value={other} type="email" />
    <Field label={t.linking.sendAs}>
      {#snippet children(field)}
        <Select {...field} value={useOther && other.trim() !== '' ? 'other' : 'own'} onchoose={(chosen) => (useOther = chosen === 'other')}>
          <option value="own">{was.address}</option>
          {#if other.trim() !== ''}<option value="other">{other.trim()}</option>{/if}
        </Select>
      {/snippet}
    </Field>
    <p class="text-13 text-muted">{t.linking.sendAsHelp}</p>
    {#if saving.failure}<Alert>{t.linking.identityFailed}</Alert>{/if}
  </div>
</Dialog>
