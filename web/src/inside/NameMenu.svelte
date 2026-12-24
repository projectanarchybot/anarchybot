<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { answersWith } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import type { Agent, ConversationSummary } from '../lib/protocol'
  import { conversationHref, newConversationHref, subjectsHref } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import { hangBeside, hangFrom } from '../ui/hang'
  import Icon from '../ui/Icon.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import { more } from '../ui/moreIcons'
  import Popover from '../ui/Popover.svelte'
  import ModelDialog from './ModelDialog.svelte'
  import ModelList from './ModelList.svelte'
  import { subjectsOf } from './subjects'

  /** The name of a conversation with one bot, which opens its other subjects. */
  let { conversation, agent }: { conversation: ConversationView; agent: Agent } = $props()

  /** Subjects the menu shows under the main conversation; all of them have a page. */
  const SHOWN = 2
  const MODELS_WIDTH = 380

  const app = useApp()
  const id = $props.id()
  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()
  let models = $state<HTMLElement>()
  /** Where the models are open: beside the menu, or on a sheet of their own once it left. */
  let choosing = $state<'beside' | 'sheet'>()
  const subjects = $derived(subjectsOf(app.workspace?.conversations ?? [], agent.id))
  // The one open is always among those shown.
  const shown = $derived.by(() => {
    const latest = subjects.others.slice(0, SHOWN)
    const open = subjects.others.find((one) => one.id === conversation.id)
    return open && !latest.includes(open) ? [...latest.slice(0, -1), open] : latest
  })

  const close = () => menu?.hidePopover()
  function chooseModel() {
    if (narrow.current) {
      close()
      choosing = 'sheet'
    } else if (menu && models) {
      hangBeside(models, menu, MODELS_WIDTH)
      models.togglePopover(true)
      models.focus()
    }
  }
  function details() {
    close()
    app.details = agent.id
  }
</script>

{#snippet subject(one: ConversationSummary, name: string)}
  {const open = $derived(one.id === conversation.id)}
  <MenuItem {name} icon="messageCircle" checked={open} news={!open && app.hasNews(one) ? t.inside.news : undefined} href={conversationHref(one.id)} onclick={close} />
{/snippet}

<!-- The heading is the name of the conversation; the button says first what it does, so that it
     is not taken for a message that begins with the same words. -->
<h1 class="min-w-0 text-18 font-semibold max-mid:text-16" aria-label={conversation.title} bind:this={opener}>
  <button
    type="button"
    class="flex max-w-full items-center gap-1.5 text-left"
    popovertarget={id}
    title={t.inside.switchSubject}
    aria-label="{t.inside.switchSubject}: {conversation.title}"
  >
    <span class="truncate">{conversation.title}</span>
    <Icon name="chevronDown" size={15} class="text-muted" />
  </button>
</h1>

<Popover {id} style="--width: 300px" sheet bind:element={menu} onbeforetoggle={(event) => event.newState === 'open' && menu && opener && hangFrom(menu, opener)}>
  {#if narrow.current}
    <div class="flex items-center gap-3 px-3.5 pb-3">
      <Bot {agent} size={48} state="listening" />
      <div class="min-w-0 flex-1">
        <h2 class="truncate text-18 font-semibold">{agent.name}</h2>
        <p class="truncate text-13 text-muted">{agent.role}</p>
      </div>
      <Button class="h-11 px-4" onclick={details}>{t.inside.details}</Button>
    </div>
  {/if}
  <ul class="flex flex-col gap-0.5">
    <MenuItem
      name={t.inside.model}
      icon={more.cpu}
      count={answersWith(agent, app.workspace)}
      after={more.chevronRight}
      expanded={choosing === 'beside'}
      onclick={chooseModel}
    />
    <li><hr class="mx-3 my-1.5 border-line" /></li>
    {#if subjects.main}{@render subject(subjects.main, t.inside.main)}{/if}
    {#each shown as one (one.id)}
      {@render subject(one, one.title)}
    {/each}
    {#if app.participates}
      <MenuItem name={t.newSubject} icon="squarePen" ruled href={newConversationHref(agent.id)} onclick={close} />
    {/if}
    <MenuItem name={t.inside.allSubjects} icon={more.messages} count={subjects.count} after={narrow.current ? more.chevronRight : undefined} ruled={!app.participates} href={subjectsHref(agent.id)} onclick={close} />
    {#if !narrow.current}<MenuItem name={t.inside.detailsOf(agent.name)} icon={more.user} onclick={details} />{/if}
  </ul>
  <!-- Inside the menu, so that using it does not close the menu. -->
  <Popover
    id="{id}-models"
    style="--width: {MODELS_WIDTH}px"
    role="dialog"
    aria-label={t.inside.modelOf(agent.name)}
    tabindex={-1}
    bind:element={models}
    onbeforetoggle={(event) => (choosing = event.newState === 'open' ? 'beside' : undefined)}
  >
    {#if choosing === 'beside'}<ModelList agentId={agent.id} conversationId={conversation.id} />{/if}
  </Popover>
</Popover>

{#if choosing === 'sheet'}
  <ModelDialog agentId={agent.id} name={agent.name} conversationId={conversation.id} onclose={() => (choosing = undefined)} />
{/if}
