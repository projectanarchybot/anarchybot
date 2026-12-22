<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { parentFolder } from '../lib/folders'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'
  import Popover from '../ui/Popover.svelte'

  /** `top` is where the button that opens the menu ends. */
  type Props = { workspace: Workspace; id: string; top: number }
  let { workspace, id, top }: Props = $props()

  const app = useApp()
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

<Popover {id} style="--top: {top}px; --left: 16px; --width: 340px" bind:element={menu}>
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
