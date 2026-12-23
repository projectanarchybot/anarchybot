<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Approval } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import AskForm from './AskForm.svelte'
  import CardDialog from './CardDialog.svelte'
  import { kept } from './kept.svelte'
  import KeptRow from './KeptRow.svelte'

  let { approval }: { approval: Approval } = $props()

  const app = useApp()
  const asking = new Asking()
  void asking.run(() => kept.change(app, { type: 'keptForPages' }))
  const card = $derived(kept.now?.card)

  /** The code on the back: used now, never kept. */
  let code = $state('')
  let changing = $state(false)
</script>

<AskForm
  {approval}
  refuseLabel={t.requests.no}
  submitLabel={t.sites.pay(approval.command ?? '')}
  written={() => ({ type: 'writePayment', approvalId: approval.id, code })}
>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <KeptRow
    icon="wallet"
    tone="blue"
    title={card ? t.sites.cardEnding(card.tail) : t.sites.noCard}
    detail={card ? t.sites.cardOf(card.holder, card.expiry) : t.sites.onlyYes}
  >
    {#snippet end()}
      <Button look="quiet" class="h-11 px-3" onclick={() => (changing = true)}>{t.change}</Button>
    {/snippet}
  </KeptRow>
  <div class="flex flex-col gap-2">
    <Field label={t.sites.code}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={code} inputmode="numeric" maxlength={4} required />
      {/snippet}
    </Field>
    <p class="text-13 text-muted">{t.sites.codeNote}</p>
  </div>
</AskForm>

<!-- Outside the form above: a dialog has a form of its own. -->
{#if changing}
  <CardDialog onclose={() => (changing = false)} />
{/if}
