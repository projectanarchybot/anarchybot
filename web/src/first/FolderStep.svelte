<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { parentFolder } from '../lib/folders'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const asking = new Asking()
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
<ul class="flex max-h-60 flex-col gap-2 overflow-y-auto">
  {#each workspace.projects as project (project.id)}
    {const chosen = $derived(project.id === workspace.project?.id)}
    <li>
      <button
        type="button"
        class={['flex h-15 w-full items-center gap-3 rounded-[18px] px-3.5 text-left', chosen && 'bg-blue-soft']}
        aria-pressed={chosen}
        onclick={() => void asking.run(() => app.changeProject(project.id))}
      >
        <Icon name={chosen ? more.folderOpen : 'folder'} size={20} class={chosen ? 'text-blue-ink' : 'text-muted'} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate font-medium">{project.name}</span>
          <span class="truncate text-12 text-muted">{parentFolder(project.path)}</span>
        </span>
        {#if chosen}<Icon name="check" class="text-blue-ink" />{/if}
      </button>
    </li>
  {/each}
</ul>
<Button class="flex h-11 w-full items-center justify-center gap-2 px-4.5" onclick={() => (app.openingFolder = true)}>
  <Icon name={more.folderSearch} />{t.projects.open}
</Button>
