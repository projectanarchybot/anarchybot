<script lang="ts">
  import { tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { QueueChange } from '../lib/protocol'
  import { dragged } from '../folders/drag'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import type { IconSource } from '../ui/icons'
  import TextDialog from '../ui/TextDialog.svelte'
  import { tell } from './tell'

  /** What the person asked while a bot worked, in the order it will be read. */
  let { conversation }: { conversation: ConversationView } = $props()

  const app = useApp()
  const titleId = $props.id()
  const rows = dragged('application/x-anarchy-queued')
  // Only what oneself asked can be moved, changed or taken out.
  const waiting = $derived(
    conversation.waiting.flatMap((id) => {
      const one = conversation.message(id)
      return one && !app.otherPerson(one.by) ? [one] : []
    }),
  )

  let list = $state<HTMLElement>()
  let changing = $state.raw<MessageView>()
  /** The button that was pressed, which moving its line takes the focus from. */
  let pressed: { id: string; button: string } | undefined

  $effect(() => {
    void waiting
    if (!pressed) return
    const { id, button } = pressed
    void tick().then(() => {
      if (!list || list.contains(document.activeElement)) return
      const row = list.querySelector(`[data-queued="${id}"]`) ?? list
      ;(row.querySelector<HTMLElement>(`[data-button="${button}"] button`) ?? row.querySelector('button'))?.focus()
    })
  })

  const change = (what: QueueChange) => void tell(app, conversation, { type: 'queue', conversationId: conversation.id, change: what })

  function move(id: string, to: number) {
    const ids = waiting.map((one) => one.id).filter((one) => one !== id)
    if (to < 0 || to > ids.length || ids.length === waiting.length) return
    ids.splice(to, 0, id)
    change({ kind: 'order', ids })
  }
</script>

{#snippet act(id: string, button: string, icon: IconSource, label: string, run: () => void)}
  <span class="contents" data-button={button}>
    <IconButton
      {icon}
      {label}
      size={44}
      iconSize={16}
      onclick={() => {
        pressed = { id, button }
        run()
      }}
    />
  </span>
{/snippet}

{#if waiting.length > 0}
  <section class="flex flex-col gap-2.5" aria-labelledby={titleId}>
    <h2 class="text-13 font-medium text-muted" id={titleId}>{t.queue.title}</h2>
    <ol class="flex max-h-52 flex-col gap-2.5 overflow-y-auto" bind:this={list}>
      {#each waiting as one, at (one.id)}
        <li
          class="flex h-13 flex-none items-center gap-2.5 rounded-[18px] bg-field pr-1 pl-3.5"
          data-queued={one.id}
          draggable="true"
          ondragstart={(event) => rows.carry(event, one.id)}
          {@attach rows.takes((id) => move(id, at))}
        >
          <span class="text-13 font-semibold text-muted tabular-nums" aria-hidden="true">{at + 1}</span>
          <button type="button" class="flex h-11 min-w-0 flex-1 items-center text-left" aria-label={t.queue.change(one.plainText)} onclick={() => (changing = one)}>
            <span class="truncate">{one.plainText}</span>
          </button>
          {#if at > 0}{@render act(one.id, 'up', 'arrowUp', t.queue.up(one.plainText), () => move(one.id, at - 1))}{/if}
          {#if at < waiting.length - 1}{@render act(one.id, 'down', more.arrowDown, t.queue.down(one.plainText), () => move(one.id, at + 1))}{/if}
          {@render act(one.id, 'drop', 'x', t.queue.drop(one.plainText), () => change({ kind: 'drop', id: one.id }))}
        </li>
      {/each}
    </ol>
  </section>
{/if}

{#if changing}
  <TextDialog
    title={t.queue.changing}
    label={t.queue.field}
    text={changing.plainText}
    onclose={() => (changing = undefined)}
    onsave={(text) => {
      change({ kind: 'text', id: changing!.id, text })
      changing = undefined
    }}
  />
{/if}
