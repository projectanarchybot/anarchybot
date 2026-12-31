<script lang="ts">
  import ListFolders, { type Grip } from '../folders/ListFolders.svelte'
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { appOf } from '../lib/apps'
  import { t } from '../lib/page-texts'
  import type { Automation, AutomationPlan, FolderChange, ListFolder, Workspace } from '../lib/protocol'
  import { APPS, automationHref, NEW_AUTOMATION_ID, newId } from '../lib/route'
  import AppIcon from '../ui/AppIcon.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import { faceOf } from '../routines/examples'
  import { examples } from './plan'

  type Props = {
    workspace: Workspace
    /** Absent until the server answers. */
    automations?: Automation[]
    selected?: string
    folders: ListFolder[]
    onfolders: (change: FolderChange) => void
    onturn: (automation: Automation, on: boolean) => void
    onexample: (plan: AutomationPlan) => void
  }
  let { workspace, automations, selected, folders, onfolders, onturn, onexample }: Props = $props()

  const app = useApp()
  const words = $derived(t.automations)
  const bots = $derived(choosable(workspace.agents))
  const ready = $derived(examples(newId()))
</script>

{#snippet rows(ids: string[], grip: Grip)}
  <ul class="flex flex-col gap-0.5">
    {#each ids.flatMap((id) => automations?.filter((one) => one.id === id) ?? []) as one (one.id)}
      {const agent = $derived(app.agent(one.steps[0]?.agentId ?? ''))}
      <li class={['flex min-h-19 items-center gap-3 rounded-[20px] pr-3 data-dropping:bg-blue-soft', one.id === selected ? 'bg-field' : 'mid:hover:bg-field/60']} {@attach grip(one.id)}>
        <a class="flex min-w-0 flex-1 items-center gap-3 self-stretch rounded-[20px] py-3 pl-3" href={automationHref(one.id)} aria-current={one.id === selected ? 'page' : undefined}>
          <Bot {agent} size={44} state={one.on ? 'listening' : 'resting'} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-semibold">{one.name}</span>
            <span class="truncate text-13 text-muted">{words.sentence(agent.name, one.steps[0]?.task ?? '')}</span>
          </span>
        </a>
        {#if one.proposed}
          <Tag tone="orange">{words.proposal}</Tag>
        {:else}
          <Switch disabled={!app.participates} aria-label={words.turn(one.name)} checked={one.on} onchange={(event) => onturn(one, event.currentTarget.checked)} />
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-3.5 px-5 pt-5.5 pb-3.5 max-mid:px-4 max-mid:pt-3">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={APPS} />{:else}<AppIcon app={appOf('automacoes')} size={48} />{/if}
    <div class="min-w-0 flex-1">
      <h1 class="text-22 font-semibold">{t.apps.automacoes}</h1>
      {#if !narrow.current}<p class="text-13 text-muted">{t.appNotes.automacoes}</p>{/if}
    </div>
    <!-- Whoever only reads adds nothing. -->
    {#if app.participates && bots.length > 0}<IconButton icon="plus" label={words.add} look="strong" size={44} href={automationHref(NEW_AUTOMATION_ID)} />{/if}
  </header>

  <div class="min-h-0 flex-1 overflow-y-auto px-3 pb-4">
    <div class="flex flex-col gap-2">
      <ListFolders kind="automations" {folders} ids={(automations ?? []).map((one) => one.id)} onchange={onfolders} {rows} />
      {#if automations?.length === 0}
        {#if bots.length === 0}<NoBot />{:else}<p class="px-3 py-3 text-muted">{words.none}</p>{/if}
      {/if}
    </div>

    {#if app.participates && bots.length > 0}
      <h2 class="px-2.5 pt-5 pb-1.5 text-13 font-medium text-muted">{words.examplesTitle}</h2>
      <ul class="flex flex-col">
        {#each ready as { plan, color, does } (plan.name)}
          <li class="flex min-h-16 items-center gap-3 px-3">
            <Bot agent={faceOf(color)} size={36} state="listening" />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="font-medium">{plan.name}</span>
              <span class="text-13 text-muted">{words.sentence(words.aBot, does)}</span>
            </span>
            <Button class="h-10 px-4 max-mid:h-11" aria-label={t.useNamed(plan.name)} onclick={() => onexample(plan)}>{t.use}</Button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</main>
