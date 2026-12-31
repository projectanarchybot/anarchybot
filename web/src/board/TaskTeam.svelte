<script module lang="ts">
  import { later } from '../lib/lazy'

  const deliverDialog = later(() => import('./DeliverDialog.svelte'))
  const textDialog = later(() => import('../ui/TextDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { fileSize } from '../lib/page-format'
  import type { Delivery, Item, TaskPerson, TeamworkQuestion } from '../lib/protocol'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Initial from '../people/Initial.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Tag from '../ui/Tag.svelte'

  /** `rev` changes when any task did, so that the team is asked again. */
  type Props = { item: Item; rev: number | undefined }
  let { item, rev }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const asked = latest(() => {
    void rev
    const id = item.id
    return () => app.ask({ type: 'taskTeam', id })
  })
  const team = $derived(asked.value)
  const people = $derived(team?.people ?? [])
  const waiting = $derived(team?.deliveries.filter((one) => one.approved === undefined) ?? [])
  const mine = $derived(people.find((one) => !one.bot && one.who === app.person))
  const mayDeliver = $derived(!!mine && !mine.done && !team?.checks && !waiting.some((one) => one.who === app.person))
  /** What was last asked of me to change, while I have not handed it in again. */
  const sentBack = $derived(mayDeliver ? team?.deliveries.find((one) => one.who === app.person && one.approved === false) : undefined)

  let delivering = $state(false)
  let adjusting = $state<Delivery>()

  const send = (question: TeamworkQuestion) => doing.run(() => app.ask(question))
  const id = $derived(item.id)

  const named = (one: TaskPerson) => (one.bot ? (app.agent(one.who)?.name ?? one.name) : one.name || t.owner)
  const nameOf = (who: string) => {
    const found = people.find((one) => one.who === who)
    return found ? named(found) : ''
  }

  const actions = (one: TaskPerson) =>
    [
      team?.manages && !one.leads && { name: t.board.team.lead, chosen: () => void send({ type: 'leadTask', id, who: one.who }) },
      team?.checks && { name: one.done ? t.board.team.reopen : t.board.team.finish, chosen: () => void send({ type: 'finishPart', id, who: one.who, done: !one.done }) },
      (team?.manages || one.who === app.person) && { name: t.board.team.takeOut, danger: true, chosen: () => void send({ type: 'leaveTask', id, who: one.who }) },
    ].filter((action) => !!action)
  const others = $derived(
    (team?.others ?? []).map((one) => ({ name: named(one), key: one.who, chosen: () => void send({ type: 'joinTask', id, who: one.who, bot: one.bot }) })),
  )
  const hrefOf = (file: Delivery['files'][number]) => `/${file.attachment ? 'attachments' : 'documents'}/${file.id}`
</script>

{#snippet face(one: TaskPerson, tone: number)}
  {#if one.bot}
    <Bot agent={app.agent(one.who)} size={36} />
  {:else if one.leads}
    <span class="flex size-9 flex-none items-center justify-center rounded-full bg-strong text-15 font-semibold text-on-strong uppercase" aria-hidden="true">{named(one).slice(0, 1)}</span>
  {:else}
    <Initial name={named(one)} {tone} person={one.who} />
  {/if}
{/snippet}

{#if doing.failure || asked.failure}<Alert>{doing.failure ?? asked.failure}</Alert>{/if}

{#if team && people.length > 0}
  <section class="flex flex-none flex-col gap-3" aria-label={t.board.team.label}>
    <div class="flex flex-wrap items-center gap-2">
      {#each people as one, index (one.who)}
        {const label = $derived(one.leads ? t.board.team.leads(named(one)) : named(one))}
        <RowMenu {label} items={actions(one)}>
          {#snippet trigger(popover: string)}
            <button type="button" class={['flex min-h-11 min-w-9 items-center justify-center rounded-full', one.done && 'opacity-60']} aria-label={label} popovertarget={popover}>
              {@render face(one, index)}
            </button>
          {/snippet}
        </RowMenu>
      {/each}
      <span class="min-w-0 flex-1">{list(people.map(named))}</span>
      {#if others.length > 0}<RowMenu label={t.board.team.add} icon="plus" size={44} items={others} />{/if}
    </div>
    <p class="text-13 text-muted">{t.board.team.whenAll} {t.board.team.sees}</p>
  </section>

  {#each waiting as delivery (delivery.id)}
    {const who = $derived(people.find((one) => one.who === delivery.who))}
    <section class="flex flex-none flex-col gap-3 rounded-[18px] bg-field p-3" aria-label={t.board.team.delivered(nameOf(delivery.who))}>
      <div class="flex items-center gap-3">
        {#if who}{@render face(who, 1)}{/if}
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="font-semibold">{t.board.team.delivered(nameOf(delivery.who))}</span>
          <span class="text-13 break-words text-muted">{delivery.text}</span>
        </span>
        <Tag tone="orange">{t.board.team.check}</Tag>
      </div>
      {#each delivery.files as file (file.id)}
        <div class="flex items-center gap-3">
          <Icon name={more.fileText} size={24} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-medium">{file.name}</span>
            <span class="text-13 text-muted">{fileSize(file.bytes)}</span>
          </span>
          <a class="flex h-9 flex-none items-center rounded-full font-medium surface px-4.5" href={hrefOf(file)} target="_blank" rel="noreferrer">{t.board.team.openFile}</a>
        </div>
      {/each}
      {#if who && who.returned > 0}<p class="text-13 text-muted">{t.board.team.returned(who.returned)}</p>{/if}
      {#if team.checks}
        <div class="flex flex-wrap gap-2">
          <Button look="strong" class="h-11 px-4.5" onclick={() => void send({ type: 'judge', delivery: delivery.id, approved: true, why: '' })}>{t.board.team.approve}</Button>
          <Button class="h-11 px-4.5" onclick={() => (adjusting = delivery)}>{t.board.team.adjust}</Button>
        </div>
      {:else}
        <p class="text-13 text-muted">{t.board.team.awaiting}</p>
      {/if}
    </section>
  {/each}

  {#if sentBack}<p class="text-13 text-orange-ink">{t.board.team.asked(sentBack.why)}</p>{/if}
  {#if mayDeliver}
    <Button look="strong" class="h-11 flex-none self-start px-4.5" onclick={() => (delivering = true)}>{t.board.team.deliver}</Button>
  {/if}
{:else if others.length > 0}
  <RowMenu label={t.board.team.addSomeone} items={others}>
    {#snippet trigger(popover: string)}
      <button type="button" class="flex h-11 items-center gap-2 self-start rounded-full px-2 font-medium text-muted" popovertarget={popover}>
        <Icon name="users" size={16} />{t.board.team.addSomeone}
      </button>
    {/snippet}
  </RowMenu>
{/if}

{#if delivering}
  {#await deliverDialog() then { default: DeliverDialog }}
    <DeliverDialog
      onclose={() => (delivering = false)}
      onsave={(text, documents) => {
        delivering = false
        void send({ type: 'deliver', id, text, documents })
      }}
    />
  {/await}
{/if}
{#if adjusting}
  {#await textDialog() then { default: TextDialog }}
    <TextDialog
      title={t.board.team.adjustTitle}
      label={t.board.team.adjustTitle}
      text=""
      submitLabel={t.board.team.adjust}
      onclose={() => (adjusting = undefined)}
      onsave={(why) => {
        void send({ type: 'judge', delivery: adjusting!.id, approved: false, why })
        adjusting = undefined
      }}
    />
  {/await}
{/if}
