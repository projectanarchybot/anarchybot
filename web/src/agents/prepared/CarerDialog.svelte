<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { t } from '../../lib/page-texts'
  import Alert from '../../ui/Alert.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import Select from '../../ui/Select.svelte'

  /** The person who takes care of a bot, and so receives its notices. */
  type Props = { agentId: string; onclose: () => void }
  let { agentId, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const people = $derived(app.workspace?.people ?? [])
  let chosen = $state('')
  let loaded = $state(false)

  void asking.run(async () => {
    chosen = (await app.ask({ type: 'botCarer', agentId })) ?? ''
    loaded = true
  })

  async function save() {
    if (loaded && (await asking.run(() => app.ask({ type: 'setBotCarer', agentId, person: chosen || undefined })))) onclose()
  }
</script>

<Dialog title={t.prepared.carer} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={() => void save()} width={460}>
  <div class="flex flex-col gap-3">
    <p class="text-13 text-muted">{t.prepared.carerNote}</p>
    <Select aria-label={t.prepared.carer} value={chosen} onchoose={(value) => (chosen = value)}>
      <option value="">{t.prepared.nobody}</option>
      {#each people as person (person.id)}
        <option value={person.id}>{app.otherPerson(person.id) ?? t.you}</option>
      {/each}
    </Select>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
