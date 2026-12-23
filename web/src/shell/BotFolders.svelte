<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import type { Agent, ConversationFolder, Workspace } from '../lib/protocol'
  import { remembered } from '../lib/storage'
  import { t } from '../lib/page-texts'
  import BotStack from '../ui/BotStack.svelte'
  import Count from '../ui/Count.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import { takesBot } from './arranging'
  import BotRow from './BotRow.svelte'

  /** Those that hold a bot of the list, with the bots in each, in the order of the list. */
  type Props = { workspace: Workspace; shelves: { folder: ConversationFolder; bots: Agent[] }[]; pinned: Set<string> }
  let { workspace, shelves, pinned }: Props = $props()

  /** A bot put in a folder does not go out of sight: which ones are shut is of this device alone. */
  const shut = new SvelteSet<string>()
  const key = (id: string) => `bot-folder:${id}`
  $effect.pre(() => {
    for (const { folder } of shelves) if (remembered.read(key(folder.id))) shut.add(folder.id)
  })

  function turn(id: string) {
    const shutting = !shut.has(id)
    if (shutting) shut.add(id)
    else shut.delete(id)
    remembered.write(key(id), shutting ? 'shut' : undefined)
  }
</script>

<!-- The bots of the person by subject, each folder over what it holds. -->
{#each shelves as { folder, bots } (folder.id)}
  {const open = $derived(!shut.has(folder.id))}
  {const waiting = $derived(workspace.requests.filter((one) => bots.some((bot) => bot.id === one.agentId)).length)}
  <button
    type="button"
    class="flex h-9 flex-none items-center gap-2 rounded-[14px] text-left data-dropping:bg-blue-soft"
    aria-expanded={open}
    onclick={() => turn(folder.id)}
    {@attach takesBot(folder.id)}
  >
    <Icon name={open ? 'chevronDown' : more.chevronRight} size={16} class="text-muted" />
    <span class="min-w-0 flex-1 truncate text-13 font-semibold">{folder.name}</span>
    {#if open}
      <span class="text-13 text-muted tabular-nums">{bots.length}</span>
    {:else}
      <BotStack agents={bots.slice(0, 3)} size={24} />
      {#if waiting > 0}<Count value={waiting} solid /><span class="sr-only">{t.waitingForYou}</span>{/if}
    {/if}
  </button>
  {#if open}
    <ul class="flex flex-none flex-col gap-0.5" aria-label={folder.name} data-folder={folder.id}>
      {#each bots as agent (agent.id)}
        <BotRow {workspace} {agent} pinned={pinned.has(agent.id)} />
      {/each}
    </ul>
  {/if}
{/each}
