<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import RowMenu from '../ui/RowMenu.svelte'

  /** What a group knows, which is read only in it. Changed at once, not with the form around. */
  let { conversationId }: { conversationId: string } = $props()

  const app = useApp()
  const asking = new Asking()
  let changed = $state(0)
  /** The one being written: without an id it is a new one. */
  let writing = $state<{ id?: string; text: string }>()

  const facts = latest(() => {
    void changed
    return () => app.ask({ type: 'groupFacts', conversationId })
  })

  async function send(command: Parameters<typeof app.ask>[0]) {
    if (!(await asking.run(() => app.ask(command)))) return
    changed += 1
    writing = undefined
  }

  function write() {
    const text = writing?.text?.trim()
    if (text) void send({ type: 'putGroupFact', conversationId, id: writing?.id, text })
  }
</script>

<div class="flex flex-none flex-col">
  <div class="flex min-h-11 items-center gap-3">
    <IconTile icon="bookHeart" tone="pink" size={32} />
    <h3 class="min-w-0 flex-1 font-medium">{t.prepared.group}</h3>
    {#if app.participates}<IconButton icon="plus" label={t.prepared.addFact} size={44} onclick={() => (writing = { text: '' })} />{/if}
  </div>
  <ul>
    {#each facts.value ?? [] as fact (fact.id)}
      <li class="flex min-h-11 items-center gap-3">
        <span class="min-w-0 flex-1 [overflow-wrap:anywhere]">
          {fact.text}
          {#if fact.waiting}<span class="block text-13 text-muted">{t.prepared.asked}</span>{/if}
        </span>
        {#if app.participates}
          <RowMenu
            label={`${t.teamCare.more}: ${fact.text}`}
            size={44}
            items={[
              { name: t.prepared.change, icon: 'pencil', chosen: () => (writing = { ...fact }) },
              { name: t.prepared.remove, icon: 'trash', danger: true, chosen: () => void send({ type: 'removeGroupFact', conversationId, id: fact.id }) },
            ]}
          />
        {/if}
      </li>
    {/each}
  </ul>
  <!-- Not a form of its own, which would be inside that of the group: Enter keeps only this. -->
  {#if writing}
    <div class="flex flex-wrap gap-2">
      <!-- svelte-ignore a11y_autofocus (it was just asked for) -->
      <input
        class="control h-11 min-w-40 flex-1 max-mid:text-16"
        aria-label={t.prepared.fact}
        placeholder={t.prepared.fact}
        maxlength={300}
        autofocus
        bind:value={writing.text}
        onkeydown={(event) => {
          if (event.key !== 'Enter') return
          event.preventDefault()
          write()
        }}
      />
      <Button class="h-11 px-4" onclick={write}>{t.form.save}</Button>
      <Button look="quiet" class="h-11 px-3" onclick={() => (writing = undefined)}>{t.cancel}</Button>
    </div>
  {/if}
  {#if facts.failure ?? asking.failure}<Alert>{facts.failure ?? asking.failure}</Alert>{/if}
</div>
