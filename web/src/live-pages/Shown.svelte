<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Block, BlockBody, Question } from '../lib/protocol'
  import { livePageHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Act from './Act.svelte'
  import Blocks from './Blocks.svelte'

  type Props = { conversation: ConversationView; id: string }
  let { conversation, id }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const asked = latest(() => {
    void app.workspace?.pagesRev
    return () => app.ask({ type: 'livePage', id })
  })
  const page = $derived(asked.value)
  const mine = $derived(page?.mine === true && app.participates)
  const marks = $derived(page?.blocks.flatMap(({ body }) => (body.kind === 'checklist' ? body.items : [])) ?? [])
  const done = $derived(marks.filter((item) => item.done))
  const chart = $derived(page?.blocks.some(({ body }) => body.kind === 'chart'))
  const buttons = $derived(page?.blocks.flatMap(({ body }) => (body.kind === 'button' ? [body] : [])) ?? [])

  let acting = $state.raw<Extract<BlockBody, { kind: 'button' }>>()

  const tell = (question: Question) => void doing.inTurn(question, () => app.ask(question))
  const tick = (block: Block, item: number, checked: boolean) => tell({ type: 'tickPage', id, block: block.id, item, done: checked })
</script>

<!-- What a bot shows within what it says: the same blocks as a page, answered by touch. -->
{#if page}
  <div class="flex flex-col gap-2">
    <Blocks blocks={page.blocks} {page} small ontick={mine ? tick : undefined} />
    {#each buttons as button (button.label)}
      {#if mine}<Button class="h-11 self-start px-4" onclick={() => (acting = button)}>{button.label}</Button>{/if}
    {/each}
    <div class="flex flex-wrap items-center gap-2">
      {#if mine && marks.length > 0}
        <Button look="quiet" class="h-11 px-3" onclick={(event) => event.currentTarget.closest('main')?.querySelector('textarea')?.focus()}>{t.livePages.another}</Button>
        <Button look="strong" class="ml-auto h-11 px-4.5" onclick={() => app.send(conversation, t.livePages.tickedSaid(done.map((item) => item.text).join(', ')))}>
          {t.livePages.ticked(done.length)}
        </Button>
      {/if}
      {#if page.kept}
        <a class="flex h-11 items-center rounded-full surface px-4 font-medium" href={livePageHref(id)}>{t.livePages.open}</a>
      {:else if mine && chart}
        <Button class="flex h-11 items-center gap-2 px-4" onclick={() => tell({ type: 'keepPage', id })}><Icon name="appWindow" size={16} />{t.livePages.keep}</Button>
      {/if}
    </div>
    {#if asked.failure ?? doing.failure}<Alert>{asked.failure ?? doing.failure}</Alert>{/if}
  </div>
{/if}

{#if page && acting}
  <Act {page} button={acting} onclose={() => (acting = undefined)} />
{/if}
