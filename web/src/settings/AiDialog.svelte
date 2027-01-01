<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { moneyOf } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AiReport, ProviderInfo } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import OutLink from '../ui/OutLink.svelte'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AiModelsDialog from './AiModelsDialog.svelte'
  import type { Ai } from './ais'

  /** Linking a service of models known by itself, and looking after what is linked. */
  type Props = { ai: Ai; linked: ProviderInfo | undefined; balance: AiReport['balance']; onclose: () => void }
  let { ai, linked, balance, onclose }: Props = $props()

  /** How often the settings are looked at while the yes is given on the other page. */
  const EVERY_MS = 1500

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ais)
  /** Lives only while the dialog is open. */
  let key = $state('')
  /** The page of the yes; `null` while it is asked for, absent where none comes back here. */
  let page = $state(untrack((): string | null | undefined => (ai.yes && !linked ? null : undefined)))
  let pasting = $state(false)
  let problem = $state<AiReport['problem']>()
  let choosing = $state(false)

  const typing = $derived(linked !== undefined || page === undefined || pasting)

  onMount(() => {
    if (page !== null) return
    // Without the page there is still the key.
    void asking.run(async () => (page = (await app.ask({ type: 'enterAi', id: ai.id })).url)).then((done) => {
      if (!done) page = undefined
    })
  })

  // The yes is given on another page: this one hears of it by looking.
  $effect(() => {
    if (!page || linked) return
    const timer = setInterval(() => void app.change({ type: 'settings' }).catch(() => {}), EVERY_MS)
    return () => clearInterval(timer)
  })
  let waited = false
  $effect(() => {
    if (!linked) waited = true
    else if (waited && page) onclose()
  })

  async function link() {
    const typed = key.trim()
    if (typed === '') return
    const done = await asking.run(async () => {
      problem = (await app.ask({ type: 'linkAi', id: ai.id, key: typed })).problem
      if (!problem) await app.change({ type: 'settings' })
    })
    if (done && !problem) onclose()
  }
</script>

{#if choosing && linked}
  <AiModelsDialog {ai} {linked} onclose={() => (choosing = false)} />
{:else}
  <Dialog
    title={ai.name}
    submitLabel={typing ? words.link : undefined}
    busy={asking.busy}
    dimmed
    {onclose}
    onsubmit={() => void link()}
  >
    <div class="flex flex-col gap-4">
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      {#if problem}<Alert>{t.services.problems[problem as 'key' | 'offline' | 'failing' | 'redirect' | 'noResponses' | 'noModels']}</Alert>{/if}
      {#if linked}
        {#if balance}<p class="font-semibold">{words.balance(moneyOf(balance.amount, balance.currency))}</p>{/if}
        <Button class="h-11 w-full" onclick={() => (choosing = true)}>{words.allModels}</Button>
      {:else if page === null}
        <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{t.entry.starting}</p>
      {:else if page}
        <OutLink href={page} label={words.open('openrouter.ai')} />
        <p class="text-13 text-muted">{words.yes}</p>
        {#if !pasting}<Button look="quiet" class="h-11 self-start" onclick={() => (pasting = true)}>{words.pasteInstead}</Button>{/if}
      {/if}
      {#if typing}
        <Field label={t.services.key}>
          {#snippet children(field)}
            <SecretInput {field} bind:value={key} />
          {/snippet}
        </Field>
        <OutLink href={ai.keys} label={words.makeKey} />
      {/if}
      {#if linked}
        <div class="flex items-center justify-between gap-3">
          <p class="text-13 text-muted">{t.services.keyEnding(linked.keyEnd ?? '')}</p>
          <RemoveButton
            label={t.services.remove}
            title={t.services.removeTitle(ai.name)}
            text={t.services.removeText}
            onremove={() => void asking.run(() => app.change({ type: 'removeProvider', id: ai.id })).then((done) => done && onclose())}
          />
        </div>
      {/if}
    </div>
  </Dialog>
{/if}
