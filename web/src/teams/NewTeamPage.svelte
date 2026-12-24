<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { ReadyTeam, Workspace } from '../lib/protocol'
  import { CHATS, conversationHref, newId, teamHref } from '../lib/route'
  import { coordinator } from '../team/coordinator'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { iconNamed } from '../ui/named'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Switch from '../ui/Switch.svelte'
  import BotDialog from './BotDialog.svelte'
  import { proposedRows, readyRows, type Row } from './rows'
  import { teamWords } from './words'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const making = new Asking()

  let ready = $state.raw<ReadyTeam[]>([])
  app.ask({ type: 'readyTeams' }).then(
    (teams) => (ready = teams),
    () => {},
  )

  /** Nothing is chosen for the person. */
  let picked = $state<ReadyTeam['key'] | 'scratch' | 'proposed'>()
  let rows = $state<Row[]>([])
  let goal = $state('')
  let meeting = $state(true)
  let linking = $state(false)
  let changing = $state.raw<Row>()

  const team = $derived(ready.find((one) => one.key === picked))
  const words = $derived(team && teamWords(team.key))
  const name = $derived(words?.name ?? (picked === 'proposed' ? goal.trim().slice(0, 60) : t.teams.panelName))
  const going = $derived(rows.filter((row) => row.on))

  function pick(key: ReadyTeam['key'] | 'scratch') {
    picked = key
    const found = ready.find((one) => one.key === key)
    rows = found ? readyRows(found, workspace) : []
  }

  async function propose(event: SubmitEvent) {
    event.preventDefault()
    if (goal.trim() === '' || asking.busy) return
    await asking.run(async () => {
      const found = await app.ask({ type: 'assemble', goal: goal.trim(), ...coordinator(app, workspace) })
      if (found.length === 0) return
      picked = 'proposed'
      rows = proposedRows(found, workspace)
    })
  }

  function keep(row: Row) {
    const at = rows.findIndex((one) => one.id === row.id)
    if (at < 0) rows.push(row)
    else rows[at] = row
    changing = undefined
  }

  const added = (): Row => ({ id: newId(), area: null, name: '', role: '', does: '', shape: 'arch', color: 'blue', on: true })

  async function make() {
    const conversationId = newId()
    const bots = going.map((row, at) => ({
      agentId: newId(),
      ready: null,
      area: row.area,
      name: row.name,
      role: row.role,
      instructions: row.instructions ?? (at === 0 && team ? t.teams.lead(row.does) : row.does),
      shape: row.shape,
      color: row.color,
    }))
    const made = await making.run(() =>
      app.ask({
        type: 'makeTeam',
        conversationId,
        messageId: newId(),
        projectId: workspace.project?.id ?? null,
        ready: team?.key ?? null,
        name,
        greeting: t.teams.greeting(name),
        bots,
        numbers: words ? Object.values(words.numbers) : [t.teams.openTasks],
        meeting,
        zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      }),
    )
    if (!made) return
    if (linking) app.linking = conversationId
    location.hash = linking ? teamHref(conversationId) : conversationHref(conversationId)
  }
</script>

{#snippet model(key: ReadyTeam['key'], icon: string, color: ReadyTeam['color'])}
  {const said = $derived(teamWords(key))}
  <li>
    <button
      type="button"
      class={['flex h-37 w-full flex-col gap-3 rounded-[24px] border bg-card p-4 text-left', picked === key ? 'border-2 border-blue' : 'border-line']}
      aria-pressed={picked === key}
      onclick={() => pick(key)}
    >
      <span class="flex w-full items-start justify-between">
        <IconTile icon={iconNamed(icon)} tone={color} size={44} />
        {#if picked === key}
          <span class="flex size-6 items-center justify-center rounded-full bg-blue text-on-strong"><Icon name="check" size={15} /><span class="sr-only">{t.teams.chosen}</span></span>
        {/if}
      </span>
      <span class="flex w-full flex-col gap-0.5">
        <span class="truncate text-16 font-semibold">{said.name}</span>
        <span class="text-13 text-muted">{said.about}</span>
      </span>
    </button>
  </li>
{/snippet}

<main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-3 px-6 pt-5 pb-2 max-mid:px-3 max-mid:pt-3">
    <IconButton icon={more.arrowLeft} label={t.back} size={44} href={CHATS} />
    <p class="min-w-0 flex-1 text-18 font-semibold">{t.teams.title}</p>
  </header>
  <div class="flex flex-wrap items-start gap-6 px-7 py-4 max-mid:px-4">
    <section class="flex min-w-0 flex-[1_1_520px] flex-col gap-4">
      <div class="flex flex-col gap-1">
        <h1 class="text-28 font-semibold max-mid:text-22">{t.teams.ask}</h1>
        <p class="text-15 text-muted">{t.teams.askNote}</p>
      </div>
      <form class="flex h-14 items-center gap-2.5 rounded-full border border-outline bg-card pr-2 pl-5" onsubmit={propose}>
        <input class="min-w-0 flex-1 bg-transparent text-15 outline-none max-mid:text-16" aria-label={t.teams.ask} placeholder={t.teams.goal} bind:value={goal} />
        <IconButton icon="arrowUp" label={t.teams.propose} size={40} look="strong" type="submit" />
      </form>
      <div class="flex items-center gap-3 empty:hidden" role="status">
        {#if asking.busy}
          <Spinner label={t.teams.proposing} />
          <span class="flex-1">{t.teams.proposing}</span>
          <Button onclick={() => void app.ask({ type: 'stopAssembly' }).catch(() => {})}>{t.teams.stop}</Button>
        {/if}
      </div>
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      <ul class="grid grid-cols-1 gap-3 min-[520px]:grid-cols-2 min-[1280px]:grid-cols-3">
        {#each ready as one (one.key)}{@render model(one.key, one.icon, one.color)}{/each}
        <li>
          <button
            type="button"
            class={['flex h-37 w-full flex-col items-center justify-center gap-2.5 rounded-[24px] bg-field p-4', picked === 'scratch' && 'border-2 border-blue']}
            aria-pressed={picked === 'scratch'}
            onclick={() => pick('scratch')}
          >
            <span class="flex size-11 items-center justify-center rounded-full border border-line bg-card"><Icon name="plus" size={20} /></span>
            <span class="flex flex-col items-center">
              <span class="text-16 font-semibold">{t.teams.scratch}</span>
              <span class="text-13 text-muted">{t.teams.scratchNote}</span>
            </span>
          </button>
        </li>
      </ul>
    </section>
    {#if picked}
      <section class="flex w-93 flex-col gap-4 max-mid:w-full" aria-label={name}>
        <div class="flex flex-col gap-1 rounded-[24px] border border-line bg-card p-4.5">
          <h2 class="flex min-h-8 items-center text-16 font-semibold">{name}</h2>
          <p class="text-13 text-muted">{t.teams.adjust}</p>
          <ul class="flex flex-col gap-1">
            {#each rows as row (row.id)}
              <li class="flex h-15 items-center gap-3">
                <button type="button" class="flex min-w-0 flex-1 items-center gap-3 text-left" onclick={() => (changing = row)}>
                  <Bot agent={row} size={44} state={row.on ? 'done' : 'resting'} still />
                  <span class="flex min-w-0 flex-col">
                    <span class="truncate font-semibold">{row.name}, {row.role}</span>
                    <span class="truncate text-13 text-muted">{row.does}</span>
                  </span>
                </button>
                <Switch aria-label={row.name} bind:checked={row.on} />
              </li>
            {/each}
          </ul>
          <button type="button" class="mt-1 flex h-12 items-center gap-2.5 rounded-2xl bg-field px-3.5 text-muted" onclick={() => (changing = added())}>
            <Icon name="plus" size={18} />{t.teams.addBot}
          </button>
        </div>
        <div class="flex flex-col gap-1.5 rounded-[24px] border border-line bg-card p-4.5">
          <h2 class="flex min-h-8 items-center text-16 font-semibold">{t.teams.start}</h2>
          <label class="flex min-h-12 items-center gap-3">
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="font-medium">{t.teams.meeting}</span>
              <span class="text-13 text-muted">{t.teams.meetingNote}</span>
            </span>
            <Switch bind:checked={meeting} />
          </label>
          <div class="flex min-h-12 items-center gap-3">
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="font-medium">{words?.system ?? t.teams.system}</span>
              <span class="text-13 text-muted">{t.teams.linkNote}</span>
            </span>
            {#if app.owns}
              <Button class={['h-9 px-3.5', linking && 'bg-field']} aria-pressed={linking} onclick={() => (linking = !linking)}>{t.teams.link}</Button>
            {/if}
          </div>
        </div>
        {#if making.failure}<Alert>{making.failure}</Alert>{/if}
        <Button look="strong" class="h-12 w-full" disabled={going.length === 0 || going.length > 8 || making.busy} aria-busy={making.busy} onclick={make}>
          {t.teams.make(going.length)}
        </Button>
      </section>
    {/if}
  </div>
</main>

{#if changing}
  {const row = $derived(changing!)}
  <BotDialog
    {row}
    others={rows}
    {workspace}
    onkeep={keep}
    onremove={rows.some((one) => one.id === row.id)
      ? () => {
          rows = rows.filter((one) => one.id !== row.id)
          changing = undefined
        }
      : undefined}
    onclose={() => (changing = undefined)}
  />
{/if}
