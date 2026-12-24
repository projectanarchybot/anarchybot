<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { KeptQuestion } from '../lib/protocol'
  import { cents, homeCurrency, typedAmount } from '../things/money'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Select from '../ui/Select.svelte'
  import { kept } from './kept.svelte'
  import TextField from './TextField.svelte'

  let { onclose }: { onclose: () => void } = $props()

  /** Those a card may be in, by their symbol. */
  const CURRENCIES = [
    ['BRL', 'R$'],
    ['USD', 'US$'],
    ['EUR', '€'],
    ['GBP', '£'],
  ] as const

  const app = useApp()
  const asking = new Asking()
  const card = $derived(kept.now?.card)
  const opened = untrack(() => kept.now?.card)
  const typed = (ceiling: number | undefined) => (ceiling === undefined ? '' : typedAmount(ceiling))
  /** What is no amount goes as zero, which the server refuses: it never takes a ceiling away. */
  const ceiling = (text: string) => (text.trim() ? (cents(text) ?? 0) : undefined)

  /** Lives only while the dialog is open: a card kept is never shown again. */
  let number = $state('')
  let holder = $state(opened?.holder ?? '')
  let expiry = $state(opened?.expiry ?? '')
  let currency = $state(opened?.currency ?? homeCurrency())
  let each = $state(typed(opened?.eachLimit))
  let day = $state(typed(opened?.dayLimit))
  /** The ceilings of a card kept change without its number being typed again. */
  const needsNumber = $derived(!card || holder !== card.holder || expiry !== card.expiry)

  async function change(...questions: KeptQuestion[]) {
    const done = await asking.run(async () => {
      for (const question of questions) await kept.change(app, question)
    })
    if (done) onclose()
  }

  function save() {
    const digits = number.replace(/[\s-]/g, '')
    const ceilings = { type: 'setCardCeilings', currency, eachLimit: ceiling(each), dayLimit: ceiling(day) } as const
    if (!digits && !needsNumber) return void change(ceilings)
    void change({ type: 'putCard', number: digits, holder, expiry: expiry.trim() }, ceilings)
  }
</script>

<Dialog title={t.sites.card} submitLabel={t.sites.keepIt} width={420} busy={asking.busy} {onclose} onsubmit={save}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <Field label={t.sites.cardNumber}>
      {#snippet children(field)}
        <SecretInput {field} bind:value={number} inputmode="numeric" maxlength={23} required={needsNumber} placeholder={needsNumber ? undefined : t.keepEmpty} />
      {/snippet}
    </Field>
    <TextField label={t.sites.holder} bind:value={holder} maxlength={80} required />
    <TextField label={t.sites.expiry} bind:value={expiry} inputmode="numeric" maxlength={5} placeholder="08/29" required />
    <Field label={t.sites.currency}>
      {#snippet children(field)}
        <Select class="w-full" {...field} value={currency} onchoose={(chosen) => (currency = chosen)}>
          {#each CURRENCIES as [code, symbol] (code)}<option value={code}>{symbol}</option>{/each}
        </Select>
      {/snippet}
    </Field>
    <TextField label={t.sites.eachLimit} bind:value={each} inputmode="decimal" maxlength={16} placeholder={t.sites.noLimit} />
    <TextField label={t.sites.dayLimit} bind:value={day} inputmode="decimal" maxlength={16} placeholder={t.sites.noLimit} />
    <p class="text-13 text-muted">{t.sites.limitNote}</p>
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
