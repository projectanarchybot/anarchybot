<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { parentFolder, wholeFolder } from '../lib/folders'
  import type { Folder, Workspace } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const id = $props.id()
  const listId = `${id}-folders`
  const optionId = (index: number) => `${id}-folder-${index}`

  /** Starts beside the folder in use, where the next one most likely is. */
  let path = $state(untrack(() => (workspace.project ? `${parentFolder(workspace.project.path)}/` : '~/')))
  let folders = $state.raw<Folder[]>([])
  /** The suggestion Enter takes. None until something narrows the list, so that Enter opens what is typed. */
  let at = $state(-1)
  let refused = $state<string | undefined>()
  let busy = $state(false)
  let field = $state<HTMLInputElement>()

  $effect(() => {
    const asked = path
    // An answer about what is no longer typed is dropped.
    let outdated = false
    void app.ask({ type: 'folders', path: asked }).then(
      (found) => {
        if (outdated) return
        folders = found.folders
        at = asked.endsWith('/') || folders.length === 0 ? -1 : 0
      },
      () => {
        if (!outdated) folders = []
      },
    )
    return () => (outdated = true)
  })

  function complete(folder: Folder) {
    path = `${folder.path}/`
    // Until the folders inside it come, Enter opens it.
    at = -1
    refused = undefined
    field?.focus()
  }

  function onkeydown(event: KeyboardEvent) {
    const count = folders.length
    const marked = folders[at]
    if (event.isComposing) return
    if (event.key === 'ArrowDown' && count > 0) at = (at + 1) % count
    else if (event.key === 'ArrowUp' && count > 0) at = at <= 0 ? count - 1 : at - 1
    else if (event.key === 'Enter' && marked) complete(marked)
    else return
    event.preventDefault()
  }

  async function open() {
    busy = true
    refused = undefined
    try {
      await app.changeProject(await app.ask({ type: 'addProject', path: wholeFolder(path) }))
      app.openingFolder = false
    } catch (error) {
      refused = error instanceof Error ? error.message : String(error)
      field?.focus()
    }
    busy = false
  }
</script>

<Dialog title={t.projects.open} submitLabel={t.projects.openFolder} {busy} onclose={() => (app.openingFolder = false)} onsubmit={open}>
  <div class="flex flex-col gap-3">
    <span class="relative flex items-center">
      <Icon name="folder" class="pointer-events-none absolute left-4 text-muted" />
      <input
        class="control h-12 pl-11 max-mid:text-16"
        role="combobox"
        aria-label={t.projects.path}
        aria-expanded={folders.length > 0}
        aria-controls={listId}
        aria-activedescendant={at >= 0 ? optionId(at) : undefined}
        aria-autocomplete="list"
        aria-invalid={refused !== undefined}
        aria-describedby={`${id}-note`}
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        data-autofocus
        bind:this={field}
        bind:value={path}
        oninput={() => (refused = undefined)}
        {onkeydown}
      />
    </span>

    <!-- A list with nothing in it is not announced as one. -->
    <div
      class="flex h-50 flex-col gap-0.5 overflow-y-auto [scrollbar-width:thin]"
      id={listId}
      role={folders.length > 0 ? 'listbox' : undefined}
      aria-label={folders.length > 0 ? t.projects.suggestions : undefined}
    >
      {#each folders as folder, index (folder.path)}
        <button
          type="button"
          role="option"
          id={optionId(index)}
          tabindex="-1"
          aria-selected={index === at}
          class={['flex h-11 flex-none items-center gap-3 rounded-[14px] px-3 text-left', index === at ? 'bg-field' : 'hover:bg-field/60']}
          onclick={() => complete(folder)}
          {@attach (option) => {
            if (index === at) option.scrollIntoView({ block: 'nearest' })
          }}
        >
          <Icon name="folder" class="text-muted" />
          <span class="min-w-0 flex-1 truncate font-medium">{folder.name}</span>
          {#if folder.projectId}<span class="text-13 text-muted">{t.projects.already}</span>{/if}
          {#if index === at}<Icon name="cornerDownLeft" size={16} />{/if}
        </button>
      {/each}
    </div>

    <p class={['text-13', refused === undefined ? 'text-muted' : 'text-red-ink']} id={`${id}-note`} role="status">
      {#if refused === undefined}
        {t.projects.agentsStayInside}
      {:else}
        {t.projects.refused} <span class="break-all">({refused})</span>
      {/if}
    </p>
  </div>
</Dialog>
