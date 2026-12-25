<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { priceOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { PayChoice } from '../lib/protocol'
  import { kept, sitesIn } from '../sites/kept.svelte'
  import TextField from '../sites/TextField.svelte'
  import { cents, currencyNamed, homeCurrency } from '../things/money'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import SitesField from './SitesField.svelte'

  /** Up to where one bot pays without asking: written only here, by the person. */
  type Props = { agentId: string; choice?: PayChoice; onclose: () => void; onsaved: () => void }
  let { agentId, choice, onclose, onsaved }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const card = $derived(kept.now?.card)
  void asking.run(() => kept.change(app, { type: 'keptForPages' }))

  const opened = untrack(() => choice)
  const written = (amount: number) => priceOf({ cents: amount, currency: opened!.currency })
  let on = $state(opened !== undefined)
  let each = $state(opened ? written(opened.eachLimit) : '')
  let day = $state(opened ? written(opened.dayLimit) : '')
  let sites = $state(opened?.sites.join('\n') ?? '')
  let useCard = $state(opened?.card ?? false)
  /** Lives only while the dialog is open: a code kept is never shown again. */
  let code = $state('')

  /** What an amount typed with no symbol is in. */
  const usual = $derived(opened?.currency ?? card?.currency ?? homeCurrency())
  const hint = $derived(priceOf({ cents: 0, currency: usual }))

  /** Two amounts in two currencies are none, which the server refuses: money is not guessed. */
  function currency(): string {
    const [first, ...others] = new Set([each, day].flatMap((typed) => currencyNamed(typed) ?? []))
    return others.length > 0 ? '' : (first ?? usual)
  }

  async function save() {
    const chosen = on
      ? {
          currency: currency(),
          eachLimit: cents(each) ?? 0,
          dayLimit: cents(day) ?? 0,
          sites: sitesIn(sites),
          card: useCard,
          code: useCard ? code.trim() || undefined : undefined,
        }
      : undefined
    if (await asking.run(() => app.ask({ type: 'setPayAlone', agentId, choice: chosen }))) {
      onsaved()
      onclose()
    }
  }
</script>

<Dialog title={t.payAlone.dialog(app.agent(agentId).name)} submitLabel={t.payAlone.save} width={420} busy={asking.busy} {onclose} onsubmit={save}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <SwitchLine name={t.payAlone.ask} help={t.payAlone.askHelp} get={() => on} set={(value) => (on = value)} />
    <div class="grid grid-cols-2 gap-2.5">
      <TextField label={t.payAlone.each} bind:value={each} inputmode="decimal" maxlength={16} placeholder={hint} required={on} />
      <TextField label={t.payAlone.day} bind:value={day} inputmode="decimal" maxlength={16} placeholder={hint} required={on} />
    </div>
    <SitesField label={t.payAlone.sites} placeholder="mercado.exemplo.com" bind:value={sites} />
    <SwitchLine
      name={t.payAlone.card}
      help={kept.now && !card ? t.payAlone.noCard : t.payAlone.cardHelp}
      disabled={!card}
      get={() => useCard}
      set={(value) => (useCard = value)}
    />
    {#if useCard}
      <Field label={t.payAlone.code}>
        {#snippet children(field)}
          <SecretInput {field} bind:value={code} inputmode="numeric" maxlength={4} required={on && !opened?.card} placeholder={opened?.card ? t.keepEmpty : undefined} />
        {/snippet}
      </Field>
    {/if}
    <p class="text-13 text-muted">{t.payAlone.note}</p>
  </div>
</Dialog>
