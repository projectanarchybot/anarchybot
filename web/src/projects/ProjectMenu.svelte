<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { parentFolder } from '../lib/folders'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'
  import Popover from '../ui/Popover.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const id = $props.id()
  let menu = $state<HTMLElement>()

  /** The menu goes first, so that the focus is back on its button before anything else opens. */
  function close(then: () => void) {
    menu?.hidePopover()
    then()
  }
</script>

{#snippet line(icon: IconName, name: string, note: string, current: boolean, choose: () => void)}
  <li>
    <button
      type="button"
      class="flex h-14 w-full items-center gap-3 rounded-[18px] px-2.5 text-left hover:bg-field focus-visible:bg-field"
      aria-current={current || undefined}
      onclick={() => close(choose)}
    >
      <IconTile {icon} tone="field" />
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="truncate leading-5 font-semibold">{name}</span>
        <span class="truncate text-13 leading-[18px] text-muted">{note}</span>
      </span>
      {#if current}<Icon name="check" />{/if}
    </button>
  </li>
{/snippet}

<!-- The button comes with its menu, so that it always answers. -->
<button type="button" class="flex h-13 flex-none items-center gap-3 rounded-[18px] surface px-3 text-left" popovertarget={id}>
  <IconTile icon="folder" tone="field" />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="sr-only">{t.project}</span>
    <span class="truncate leading-5 font-semibold">{workspace.project?.name ?? t.projects.open}</span>
    {#if workspace.project}<span class="truncate text-12 text-muted">{parentFolder(workspace.project.path)}</span>{/if}
  </span>
  <Icon name="chevronsUpDown" size={16} class="text-muted" />
</button>
<!-- Right below the button. -->
<Popover {id} style="--top: {narrow.current ? 110 : 144}px; --left: 16px; --width: 340px" bind:element={menu}>
  <ul class="flex flex-col gap-1">
    {#each workspace.projects as project (project.id)}
      {@render line(
        'folder',
        project.name,
        `${parentFolder(project.path)}, ${t.projects.conversations(project.conversations)}`,
        project.id === workspace.project?.id,
        () => void app.changeProject(project.id),
      )}
    {/each}
    {#if app.owns}
      <li class="border-t border-line" aria-hidden="true"></li>
      {@render line('folderPlus', t.projects.open, t.projects.fromComputer, false, () => (app.openingFolder = true))}
    {/if}
  </ul>
</Popover>
