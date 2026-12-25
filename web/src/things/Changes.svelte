<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { ListChange } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import { ago } from './dates'
  import { namesOf } from './me'

  type Props = { changes: ListChange[] }
  let { changes }: Props = $props()

  const app = useApp()
  const undoing = new Asking()
  const names = $derived(namesOf(app))

  const sentence = (change: ListChange) =>
    t.things.changes[change.what](names.mine(change.by) ? t.things.you : change.by, change.title.toLocaleLowerCase(t.language))
</script>

<!-- What was done to the list and by whom, the latest first, with the way back. -->
<section class="flex flex-col gap-4 rounded-[24px] surface p-5 pt-6">
  <h2 class="text-16 font-semibold">{t.things.changed}</h2>
  {#if undoing.failure}<Alert>{undoing.failure}</Alert>{/if}
  {#if changes.length === 0}<p class="text-13 text-muted">{t.things.nothingChanged}</p>{/if}
  <ul class="flex flex-col">
    {#each changes.slice(0, 6) as change (`${change.id} ${change.at} ${change.what}`)}
      <li class="flex min-h-14 items-center gap-2.5">
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate font-medium">{sentence(change)}</span>
          <span class="text-13 text-muted">{ago(change.at, roughNow())}</span>
        </span>
        {#if change.latest && app.participates}
          <Button look="quiet" class="h-11 px-2" aria-label={t.things.undoNamed(sentence(change))} onclick={() => void undoing.inTurn(change.id, () => app.ask({ type: 'undoItem', id: change.id }))}>
            {t.things.undo}
          </Button>
        {/if}
      </li>
    {/each}
  </ul>
</section>
