<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { parentFolder } from '../lib/folders'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'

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

<!-- A popover of the browser: it closes with Escape or a press outside, and gives the focus back. -->
<div {id} popover style:--top="{top}px" bind:this={menu}>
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
    <li class="border-t border-line" aria-hidden="true"></li>
    {@render line('folderPlus', t.projects.open, t.projects.fromComputer, false, () => (app.openingFolder = true))}
  </ul>
</div>

<style>
  [popover] {
    position: fixed;
    inset: var(--top) auto auto 16px;
    width: min(340px, calc(100% - 32px));
    max-height: calc(100% - var(--top) - 16px);
    margin: 0;
    overflow-y: auto;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 26px;
    background: var(--card);
    color: var(--ink);
    box-shadow: 0 18px 48px #00000033;
  }

  [popover]:popover-open {
    animation: drop 120ms ease-out;
  }

  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
</style>
