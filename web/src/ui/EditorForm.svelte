<script lang="ts" generics="Fields extends { version: number; text: string }, Theirs extends { version: number; text: string }">
  import type { Snippet } from 'svelte'
  import type { Editing } from '../lib/editing.svelte'
  import Alert from './Alert.svelte'
  import EditorActions from './EditorActions.svelte'
  import Meanwhile from './Meanwhile.svelte'

  /** A form that writes over a version on the server, with what it takes to do that without losing anything. */
  type Props = {
    editing: Editing<Fields, Theirs>
    /** What is said when someone else changed it, and what its difference is called. */
    meanwhile: { note: string; label: string }
    /** Holds back saving. */
    blocked?: boolean
    removal?: { title: string; text: string; confirmLabel: string }
    class?: string
    onsaved: () => void
    onremove: () => void
    oncancel: () => void
    children: Snippet
  }
  let { editing, meanwhile, blocked = false, removal, class: extra, onsaved, onremove, oncancel, children }: Props = $props()

  const then = (done: boolean) => done && onsaved()
</script>

<form
  class={['flex min-h-full flex-col gap-4', extra]}
  onsubmit={(event) => {
    event.preventDefault()
    if (!blocked) void editing.save().then(then)
  }}
>
  {#if editing.asking.failure}<Alert>{editing.asking.failure}</Alert>{/if}
  {#if editing.theirs}
    <Meanwhile
      {...meanwhile}
      theirs={editing.theirs.text}
      mine={editing.draft.text}
      onkeep={() => void editing.keepMine().then(then)}
      ontake={() => editing.takeTheirs()}
    />
  {/if}
  {@render children()}
  <EditorActions dirty={editing.dirty} busy={editing.asking.busy} {removal} {onremove} {oncancel} />
</form>
