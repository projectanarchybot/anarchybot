<script lang="ts">
  import { narrow, useApp } from './lib/app.svelte'
  import type { Workspace } from './lib/protocol'
  import { t } from './lib/texts'
  import AgentBadge from './ui/AgentBadge.svelte'
  import Icon from './ui/Icon.svelte'
  import IconButton from './ui/IconButton.svelte'
  import MessageField from './ui/MessageField.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  let text = $state('')
  let field = $state<HTMLTextAreaElement>()
  const choosable = $derived(workspace.agents.filter((agent) => !agent.removed))
  let chosen = $state<string[]>(latestTeam())

  /** Most of the time it is the same people again. */
  function latestTeam(): string[] {
    const again = stillHere(workspace.conversations[0]?.agentIds ?? [])
    return again.length > 0 ? again : choosable.slice(0, 1).map((agent) => agent.id)
  }

  function stillHere(ids: string[]): string[] {
    return ids.filter((id) => choosable.some((agent) => agent.id === id))
  }

  function start() {
    const request = text.trim()
    const team = stillHere(chosen)
    if (request === '' || team.length === 0) {
      field?.focus()
      return
    }
    app.create(team, request)
  }
</script>

<main class="flex h-full min-w-0 flex-1 flex-col overflow-y-auto mid:rounded-[24px] mid:surface">
  {#if narrow.current}
    <div class="flex-none px-3 py-2"><IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href="#/" /></div>
  {/if}

  <form
    class="m-auto flex w-full max-w-[808px] flex-col gap-7 p-6 max-mid:m-0 max-mid:gap-5 max-mid:p-4"
    onsubmit={(event) => {
      event.preventDefault()
      start()
    }}
  >
    <h1 class="text-center text-34 font-semibold text-balance max-mid:text-left max-mid:text-22">{t.emptyTitle(workspace.project.name)}</h1>

    <div class="box">
      <MessageField
        class="max-h-[40vh] min-h-16 w-full px-2.5 pt-2 text-16 leading-[26px] mid:text-[17px]"
        rows={2}
        aria-label={t.newConversation}
        placeholder={t.emptyPlaceholder}
        autofocus
        bind:value={text}
        bind:element={field}
        onsend={start}
      />
      <div class="flex items-center gap-2">
        <IconButton icon="paperclip" label={t.attach} look="field" disabled />
        <button type="button" class="flex h-10 min-w-0 items-center gap-2 rounded-full bg-field px-3.5 font-medium" disabled>
          <Icon name="folder" size={16} />
          <span class="truncate">{workspace.project.name}</span>
          <Icon name="chevronDown" size={15} class="text-muted" />
        </button>
        <span class="flex-1"></span>
        <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" />
      </div>
    </div>

    <fieldset>
      <legend class="sr-only">{t.whoJoins}</legend>
      <div class="grid grid-cols-4 gap-3 max-mid:grid-cols-2">
        {#each choosable as agent (agent.id)}
          <label class="agent">
            <input type="checkbox" class="sr-only" value={agent.id} bind:group={chosen} />
            <span class="flex items-start justify-between">
              <AgentBadge {agent} size={44} />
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
