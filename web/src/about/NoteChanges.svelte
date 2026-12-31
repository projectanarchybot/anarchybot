<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** Changes to a memory everybody has, waiting for the yes of who wrote it. */
  let { revision }: { revision: string } = $props()

  const app = useApp()
  const answering = new Asking()
  let answered = $state(0)

  const changes = latest(() => {
    void revision
    void answered
    return () => app.ask({ type: 'noteChanges' })
  })

  async function answer(id: string, accept: boolean) {
    if (await answering.run(() => app.ask({ type: 'answerNoteChange', id, accept }))) answered += 1
  }
</script>

{#if changes.failure ?? answering.failure}<Alert>{changes.failure ?? answering.failure}</Alert>{/if}

{#each changes.value ?? [] as change (change.id)}
  <!-- Without a name it is of who is looking, who waits for the other. -->
  {const by = $derived(app.otherPerson(change.by))}
  <article class="aside-card">
    {#if by}
      <h2 class="text-16 font-semibold leading-5.5">{change.after === undefined ? t.prepared.removing(by) : t.prepared.changed(by)}</h2>
    {/if}
    <p class="text-15 leading-5.5 [overflow-wrap:anywhere]">{change.after === undefined ? `“${change.before}”` : t.prepared.became(change.before, change.after)}</p>
    {#if by}
      <div class="flex gap-2">
        <Button class="h-11 flex-1 max-mid:h-12" onclick={() => void answer(change.id, false)}>{t.prepared.keep}</Button>
        <Button look="strong" class="h-11 flex-1 max-mid:h-12" onclick={() => void answer(change.id, true)}>{t.prepared.accept}</Button>
      </div>
    {:else}
      <p class="text-13 text-muted">{t.prepared.asked}</p>
    {/if}
  </article>
{/each}
