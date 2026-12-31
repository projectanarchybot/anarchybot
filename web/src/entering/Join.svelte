<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { accept, type Acceptance } from '../lib/session'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Modal from '../ui/Modal.svelte'
  import NameField from '../ui/NameField.svelte'
  import EntryCard from './EntryCard.svelte'

  /** `inside`: this browser is in already, and stays who it is. */
  type Props = { token: string; inside: boolean }
  let { token, inside }: Props = $props()

  const app = useApp()
  const titleId = $props.id()

  let name = $state('')
  let busy = $state(false)
  let outcome = $state<Acceptance>()

  const problem = $derived(
    outcome === 'wrong' ? t.join.bad : outcome === 'name' ? t.join.badName : outcome === 'taken' ? t.join.taken : outcome === 'unreachable' ? t.enter.unreachable : undefined,
  )

  async function submit() {
    if (name.trim() === '' || busy) return
    busy = true
    outcome = await accept(token, name.trim())
    busy = false
    // The screen gives way once the server welcomes this tab, or says it waits for a yes.
    if (outcome === 'in' || outcome === 'waiting') app.invitation = undefined
    if (outcome === 'in' || outcome === 'already' || outcome === 'waiting') app.reconnect()
  }
</script>

{#if inside}
  <Modal labelledby={titleId} width={400} onclose={() => (app.invitation = undefined)}>
    <div class="flex flex-col items-start gap-4.5 p-6">
      <h2 class="text-18 font-semibold" id={titleId}>{t.join.title}</h2>
      <p class="text-muted">{t.join.already}</p>
      <Button look="strong" class="h-10 px-4.5" data-autofocus onclick={() => (app.invitation = undefined)}>{t.close}</Button>
    </div>
  </Modal>
{:else}
  <EntryCard title={t.join.title} ask={t.join.ask} onsubmit={() => void submit()}>
    <NameField bind:value={name} maxlength={40} />
    {#if problem}<Alert>{problem}</Alert>{/if}
    <Button look="strong" type="submit" class="h-13 text-16" aria-busy={busy}>{t.join.button}</Button>
  </EntryCard>
{/if}
