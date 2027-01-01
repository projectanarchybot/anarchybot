<script lang="ts">
  import HeldBack from './conversation/HeldBack.svelte'
  import { Held, writtenIn } from './conversation/held.svelte'
  import { untrack } from 'svelte'
  import MentionField from './conversation/MentionField.svelte'
  import { foldersOf } from './folders/folders'
  import GroupChips from './groups/GroupChips.svelte'
  import GroupsDialog from './groups/GroupsDialog.svelte'
  import { narrow, useApp } from './lib/app.svelte'
  import { Asking } from './lib/asking.svelte'
  import { choosable } from './lib/agents'
  import { latestTeam } from './lib/page-agents'
  import { takesFiles } from './lib/files'
  import type { Group, Question, Workspace } from './lib/protocol'
  import { NEW_AGENT_ID, newAgentHref, newId } from './lib/route'
  import { t } from './lib/page-texts'
  import ProjectSelect from './projects/ProjectSelect.svelte'
  import Bot from './ui/Bot.svelte'
  import Alert from './ui/Alert.svelte'
  import Button from './ui/Button.svelte'
  import Dialog from './ui/Dialog.svelte'
  import Icon from './ui/Icon.svelte'
  import IconButton from './ui/IconButton.svelte'
  import type { IconName } from './ui/icons'
  import { more } from './ui/moreIcons'
  import NameDialog from './ui/NameDialog.svelte'
  import Select from './ui/Select.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  let field = $state<HTMLTextAreaElement>()
  let picker = $state<HTMLInputElement>()
  let files = $state.raw<File[]>([])
  let chosen = $state.raw<string[]>(untrack(() => (app.composingWith ? [app.composingWith] : latestTeam(workspace))))
  const agents = $derived(choosable(workspace.agents))
  const team = $derived(app.agentsOf(chosen).filter((agent) => !agent.removed))
  const others = $derived(agents.filter((agent) => !chosen.includes(agent.id)))
  /** Follows the project of the tab, until another one is chosen here for this conversation. */
  let projectId = $derived(workspace.project?.id ?? '')

  const groups = $derived((workspace.groups ?? []).filter((group) => group.projectId === projectId))
  const asking = new Asking()
  let managing = $state(false)
  let naming = $state(false)

  const change = (question: Question) => void asking.run(() => app.ask(question))

  function keep({ id, projectId, name, agentIds }: Group) {
    change({ type: 'putGroup', id, projectId, name, agentIds })
  }

  function saveAsGroup(name: string) {
    naming = false
    keep({ id: newId(), projectId, name, agentIds: team.map((agent) => agent.id) })
  }

  const folders = $derived(foldersOf(workspace, projectId))
  /** A folder is of one project: changing the project leaves the conversation loose. */
  let folderId = $derived.by(() => {
    void projectId
    return ''
  })

  function bring(id: string) {
    if (!chosen.includes(id)) chosen = [...chosen, id]
  }

  function takeOut(id: string) {
    chosen = chosen.filter((other) => other !== id)
  }

  function add(more: Iterable<File>) {
    files = [...files, ...more]
  }

  // What was let go over a bot that had no conversation yet.
  $effect(() => {
    const dropped = app.dropped
    if (!dropped || dropped.conversationId !== undefined) return
    untrack(() => {
      app.dropped = undefined
      chosen = [dropped.botId]
      add(dropped.files)
    })
  })

  const held = new Held()

  function start() {
    if (held.now) return
    held.send(app.newRequest, writtenIn(app, 'newRequest'), () => {
      const ids = team.map((agent) => agent.id)
      if (!projectId || !app.startConversation(ids, { projectId, files, folderId: folderId || undefined })) field?.focus()
    })
  }
</script>

{#snippet row(icon: IconName, label: string)}
  <span class="flex w-[130px] flex-none items-center gap-2.5 text-muted max-mid:w-[104px] max-mid:gap-2">
    <Icon name={icon} />{label}
  </span>
{/snippet}

{#snippet saveGroup()}
  {#if narrow.current}
    <IconButton icon={more.bookmark} label={t.groups.save} look="outline" size={52} onclick={() => (naming = true)} />
  {:else}
    <Button look="quiet" class="flex h-10 items-center gap-2 px-2" onclick={() => (naming = true)}>
      <Icon name={more.bookmark} />{t.groups.save}
    </Button>
  {/if}
{/snippet}

<Dialog
  title={t.newConversation}
  submitLabel={t.start}
  aside={team.length > 0 ? saveGroup : undefined}
  onclose={() => app.closeComposer()}
  onsubmit={start}
>
  <div class="flex flex-col gap-4" {@attach takesFiles(app.canAttach ? add : undefined)}>
    {#if app.createRefused}<Alert>{t.notStarted(t.refusal[app.createRefused])}</Alert>{/if}
    <HeldBack {held} />
    <MentionField
      class="control h-29 flex-none py-3.5 text-15 max-mid:h-30 max-mid:text-16"
      aria-label={t.request}
      placeholder={t.emptyPlaceholder}
      data-autofocus
      inline
      readonly={held.now !== undefined}
      presentIds={chosen}
      onpick={(agent) => bring(agent.id)}
      bind:value={app.newRequest}
      bind:element={field}
      onsend={start}
    />

    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if groups.length > 0}
      <GroupChips {groups} {chosen} onchoose={(group) => (chosen = group.agentIds)} onmanage={() => (managing = true)} />
    {/if}

    <div class="flex flex-col gap-1 max-mid:gap-0">
      <div class="flex min-h-11 items-center max-mid:min-h-13 max-mid:gap-2">
        {@render row('users', t.agents)}
        <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1.5 max-mid:gap-2">
          <ul class="contents" aria-label={t.whoJoins}>
            {#each team as agent (agent.id)}
              <li>
                <!-- On a phone there is room for the badge only, and a tap takes the agent out. -->
                {#if narrow.current}
                  <button type="button" class="finger flex rounded-xl" aria-label={t.takeOut(agent.name)} onclick={() => takeOut(agent.id)}>
                    <Bot {agent} />
                  </button>
                {:else}
                  <span class="flex h-9 items-center gap-2 rounded-full bg-field pr-1.5 pl-1.5 font-medium">
                    <Bot {agent} size={24} />{agent.name}
                    <button type="button" class="flex size-6 items-center justify-center rounded-full text-muted" aria-label={t.takeOut(agent.name)} onclick={() => takeOut(agent.id)}>
                      <Icon name="x" size={14} />
                    </button>
                  </span>
                {/if}
              </li>
            {/each}
          </ul>
          {#if agents.length === 0}
            <Button class="h-9 px-3.5" onclick={() => (location.hash = newAgentHref())}>{t.createBot}</Button>
          {:else}
            <span class="relative flex size-9 items-center justify-center rounded-full border border-line max-mid:size-11">
              <Icon name="plus" size={16} />
              <!-- The system's own list, unseen over the round button. -->
              <select
                class="absolute inset-0 cursor-pointer appearance-none rounded-full opacity-0"
                aria-label={t.addAgent}
                onchange={(event) => {
                  const id = event.currentTarget.value
                  event.currentTarget.value = ''
                  if (id === NEW_AGENT_ID) location.hash = newAgentHref()
                  else bring(id)
                }}
              >
                <option value="" disabled hidden></option>
                {#each others as agent (agent.id)}
                  <option value={agent.id}>{agent.name}</option>
                {/each}
                <option value={NEW_AGENT_ID}>{t.createBot}…</option>
              </select>
            </span>
          {/if}
        </div>
      </div>

      <div class="flex min-h-11 items-center max-mid:min-h-13 max-mid:gap-2">
        {@render row('folder', t.folder)}
        <ProjectSelect {workspace} bind:value={projectId} />
      </div>

      {#if folders.length > 0}
        <div class="flex min-h-11 items-center max-mid:min-h-13 max-mid:gap-2">
          {@render row('folderPlus', t.folders.keepIn)}
          <Select look="chip" aria-label={t.folders.keepIn} value={folderId} onchoose={(chosen) => (folderId = chosen)}>
            <option value="">{t.folders.none}</option>
            {#each folders as folder (folder.id)}
              <option value={folder.id}>{folder.name}</option>
            {/each}
          </Select>
        </div>
      {/if}

      {#if app.canAttach}
        <div class="flex min-h-11 items-center max-mid:min-h-13 max-mid:gap-2">
          {@render row('paperclip', t.attachments)}
          <div class="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
            {#each files as file, index (index)}
              <span class="flex h-9 min-w-0 items-center gap-1.5 rounded-full bg-field pr-1.5 pl-3.5">
                <span class="truncate">{file.name}</span>
                <button type="button" class="flex size-6 items-center justify-center rounded-full text-muted" aria-label={t.takeOut(file.name)} onclick={() => (files = files.filter((other) => other !== file))}>
                  <Icon name="x" size={14} />
                </button>
              </span>
            {/each}
            <button
              type="button"
              class="h-9 rounded-full border border-dashed border-outline px-3.5 text-muted max-mid:h-11 max-mid:border-solid max-mid:border-line max-mid:text-ink"
              onclick={() => picker?.click()}
            >
              {narrow.current ? t.choose : t.chooseFiles}
            </button>
          </div>
        </div>
        <input
          type="file"
          multiple
          hidden
          bind:this={picker}
          onchange={(event) => {
            add(event.currentTarget.files ?? [])
            event.currentTarget.value = ''
          }}
        />
      {/if}
    </div>
  </div>
</Dialog>

<!-- After the form, not inside it: each of these has a form of its own. -->
{#if managing}
  <GroupsDialog {groups} onchange={keep} onremove={(id) => change({ type: 'removeGroup', id })} onclose={() => (managing = false)} />
{/if}
{#if naming}
  <NameDialog title={t.groups.save} onclose={() => (naming = false)} onsave={saveAsGroup} />
{/if}
