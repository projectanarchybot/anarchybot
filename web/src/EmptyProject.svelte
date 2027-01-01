<script lang="ts">
  import HeldBack from './conversation/HeldBack.svelte'
  import { Held, writtenIn } from './conversation/held.svelte'
  import { untrack } from 'svelte'
  import MentionField from './conversation/MentionField.svelte'
  import { useApp } from './lib/app.svelte'
  import { choosable } from './lib/agents'
  import { latestTeam } from './lib/page-agents'
  import type { Workspace } from './lib/protocol'
  import { t } from './lib/page-texts'
  import ProjectSelect from './projects/ProjectSelect.svelte'
  import Bot from './ui/Bot.svelte'
  import Alert from './ui/Alert.svelte'
  import Icon from './ui/Icon.svelte'
  import IconButton from './ui/IconButton.svelte'
  import NoBot from './ui/NoBot.svelte'

  type Props = { workspace: Workspace & Required<Pick<Workspace, 'project'>> }
  let { workspace }: Props = $props()

  const app = useApp()

  let field = $state<HTMLTextAreaElement>()
  const agents = $derived(choosable(workspace.agents))
  let chosen = $state<string[]>(untrack(() => latestTeam(workspace)))
  const team = $derived(chosen.filter((id) => agents.some((agent) => agent.id === id)))

  const held = new Held()

  function start() {
    if (held.now) return
    held.send(app.newRequest, writtenIn(app, 'newRequest'), () => {
      if (!app.startConversation(team)) field?.focus()
    })
  }
</script>

<!-- What a project with nothing in it yet shows: the first request is written right here. -->
<main class="flex h-full min-w-0 flex-1 flex-col overflow-y-auto mid:rounded-[24px] mid:surface">
  {#if agents.length === 0}
    <div class="m-auto flex w-full max-w-105 flex-col p-4"><NoBot /></div>
  {:else}
    <form
      class="m-auto flex w-full max-w-[808px] flex-col gap-7 p-6 max-mid:gap-5 max-mid:p-4"
      onsubmit={(event) => {
        event.preventDefault()
        start()
      }}
    >
      <h1 class="text-center text-34 font-semibold text-balance max-mid:text-22">{t.emptyTitle(workspace.project.name)}</h1>

      {#if app.createRefused}<Alert>{t.notStarted(t.refusal[app.createRefused])}</Alert>{/if}
      <HeldBack {held} />
      <div class="box">
        <MentionField
          class="max-h-[40vh] min-h-16 w-full px-2.5 pt-2 text-16 leading-[26px] mid:text-[calc(17px*var(--letters,1))]"
          rows={2}
          aria-label={t.request}
          placeholder={t.emptyPlaceholder}
          autofocus
          inline
          readonly={held.now !== undefined}
          presentIds={team}
          onpick={(agent) => (chosen = [...new Set([...chosen, agent.id])])}
          bind:value={app.newRequest}
          bind:element={field}
          onsend={start}
        />
        <div class="flex items-center gap-2">
          <IconButton icon="paperclip" label={t.attach} look="field" disabled />
          <ProjectSelect {workspace} icon="folder" bind:value={() => workspace.project.id, (id) => void app.changeProject(id)} />
          <span class="flex-1"></span>
          <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" />
        </div>
      </div>

      <fieldset>
        <legend class="sr-only">{t.whoJoins}</legend>
        <div class="grid grid-cols-4 gap-3 max-mid:grid-cols-2">
          {#each agents as agent (agent.id)}
            <label class="agent">
              <input type="checkbox" class="sr-only" value={agent.id} bind:group={chosen} />
              <span class="flex items-start justify-between">
                <Bot {agent} size={44} />
                <span class="tick"><Icon name="check" size={15} /></span>
              </span>
              <span class="flex flex-col gap-0.5">
                <span class="text-16 font-semibold">{agent.name}</span>
                <span class="text-13 text-muted">{agent.role}</span>
              </span>
            </label>
          {/each}
        </div>
      </fieldset>
    </form>
  {/if}
</main>

<style>
  .box {
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 14px;
    border: 1px solid var(--outline);
    border-radius: 30px;
    background: var(--card);
  }

  .box:focus-within {
    border-color: var(--blue);
    outline: 1px solid var(--blue);
    box-shadow: 0 14px 40px #1f6feb1f;
  }

  .agent {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: 22px;
    background: var(--card);
    cursor: pointer;
  }

  .agent:has(:checked) {
    border-color: var(--blue);
    outline: 1px solid var(--blue);
  }

  .agent:has(:focus-visible) {
    outline: 2px solid var(--blue);
    outline-offset: 2px;
  }

  .tick {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border: 1.5px solid var(--outline);
    border-radius: 50%;
    color: transparent;
  }

  .agent:has(:checked) .tick {
    border-color: var(--blue);
    background: var(--blue);
    color: #fff;
  }
</style>
