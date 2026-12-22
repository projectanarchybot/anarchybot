<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Folder } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Confirm from '../ui/Confirm.svelte'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import NameDialog from '../ui/NameDialog.svelte'
  import Popover from '../ui/Popover.svelte'

  type Props = { folder: Folder; size?: number }
  let { folder, size = 44 }: Props = $props()

  const app = useApp()
  const id = $props.id()

  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()
  let renaming = $state(false)
  let removing = $state(false)

  function choose(then: () => void) {
    menu?.hidePopover()
    then()
  }

  // A refusal is already logged by the connection, and the folder stays as it was.
  const ask = (question: Parameters<typeof app.ask>[0]) => void app.ask(question).catch(() => {})
</script>

{#snippet line(name: string, chosen: () => void, extra = '')}
  <li>
    <button
      type="button"
      class={['flex h-12 w-full items-center rounded-2xl px-3.5 text-left font-medium hover:bg-field focus-visible:bg-field', extra]}
      onclick={() => choose(chosen)}
    >
      {name}
    </button>
  </li>
{/snippet}

<span class="flex flex-none" bind:this={opener}>
  <IconButton icon="ellipsis" label={t.folders.more(folder.name)} {size} popovertarget={id} />
</span>
<Popover
  {id}
  style="--width: 224px"
  sheet
  bind:element={menu}
  onbeforetoggle={(event) => event.newState === 'open' && menu && opener && hangUnder(menu, opener)}
>
  <ul class="flex flex-col gap-1">
    {@render line(t.folders.rename, () => (renaming = true))}
    {@render line(t.folders.remove, () => (removing = true), 'text-red-ink')}
  </ul>
</Popover>

{#if renaming}
  <NameDialog
    title={t.folders.rename}
    name={folder.name}
    onclose={() => (renaming = false)}
    onsave={(name) => {
      renaming = false
      ask({ type: 'putFolder', projectId: folder.projectId, id: folder.id, name })
    }}
  />
{/if}
{#if removing}
  <Confirm
    icon="trash"
    title={t.folders.removeTitle(folder.name)}
    text={t.folders.removeText}
    confirmLabel={t.folders.remove}
    onconfirm={() => {
      removing = false
      ask({ type: 'removeFolder', id: folder.id })
    }}
    oncancel={() => (removing = false)}
  />
{/if}
