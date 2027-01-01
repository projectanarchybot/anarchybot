<script lang="ts">
  import { difference } from '../lib/difference'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Segmented from '../ui/Segmented.svelte'

  /** The latest change of a text: what left and what came, or the text as it stands. */
  type Props = {
    title: string
    before: string
    after: string
    /** Who changed it and when. */
    note: string
    /** Absent for who only reads. */
    onrestore?: () => void
    onclose: () => void
  }
  let { title, before, after, note, onrestore, onclose }: Props = $props()

  let view = $state<'changes' | 'after'>('changes')
  const lines = $derived(difference(before, after))
  const TONE = { same: '', added: 'bg-green-soft text-green-ink', removed: 'bg-red-soft text-red-ink' }
</script>

<Dialog {title} {onclose} onsubmit={onclose}>
  <div class="flex flex-col gap-3">
    <Segmented
      label={t.fileDiff.how}
      options={[
        { value: 'changes', label: t.fileDiff.changes },
        { value: 'after', label: t.fileDiff.after },
      ]}
      bind:value={view}
      fill
    />
    {#if view === 'changes'}
      <ul class="flex flex-col gap-0.5">
        {#each lines as line, at (at)}
          <li class={['min-h-7 rounded-[10px] px-3 py-1.5 whitespace-pre-wrap [overflow-wrap:anywhere]', TONE[line.kind]]}>
            {#if line.kind !== 'same'}<span class="sr-only">{t.fileDiff[line.kind]}: </span>{/if}{line.text}
          </li>
        {/each}
      </ul>
      <p class="text-13 text-muted">{t.fileDiff.colors} {note}</p>
    {:else}
      <p class="px-3 whitespace-pre-wrap [overflow-wrap:anywhere]">{after}</p>
      <p class="text-13 text-muted">{note}</p>
    {/if}
  </div>
  {#snippet actions()}
    {#if onrestore}<Button look="quiet" onclick={onrestore}>{t.fileDiff.restore}</Button>{/if}
    <Button onclick={onclose}>{t.shelf.close}</Button>
  {/snippet}
</Dialog>
