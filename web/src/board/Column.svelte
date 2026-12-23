<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { Item, Stage } from '../lib/protocol'
  import { NEW_TASK_ID, taskHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import { cardDrag } from './drag'
  import { STAGE_DOTS } from './look'

  type Props = {
    stage: Stage
    items: Item[]
    card: Snippet<[Item]>
    after?: Snippet
    ondrop: (id: string) => void
  }
  let { stage, items, card, after, ondrop }: Props = $props()

  const app = useApp()
  const id = $props.id()
</script>

<section
  class="flex min-h-0 min-w-0 flex-1 flex-col gap-2.5 rounded-3xl bg-field p-3"
  aria-labelledby={id}
  {@attach cardDrag.takes(ondrop)}
>
  <div class="flex h-9 flex-none items-center gap-2 px-1.5">
    <span class={['size-2.5 flex-none rounded-full', STAGE_DOTS[stage]]}></span>
    <h2 class="text-15 font-semibold" {id}>{t.board.columns[stage]}</h2>
    <span class="flex-1 text-muted tabular-nums">{items.length}</span>
    {#if stage === 'todo' && app.participates}
      <IconButton icon="plus" label={t.board.add} size={36} href={taskHref(NEW_TASK_ID)} />
    {/if}
  </div>
  <p class="flex-none px-1.5 text-13 text-muted">{t.board.hints[stage]}</p>
  <WindowedList {items} label={t.board.columns[stage]} gap={10} row={card} {after} />
</section>
