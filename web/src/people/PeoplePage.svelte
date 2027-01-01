<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('../ui/NameDialog.svelte'))
</script>

<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { choosable } from '../lib/agents'
  import { now } from '../lib/clock.svelte'
  import { daysBetween } from '../lib/format'
  import type { Invitation, People, PeopleQuestion, Role, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { SETTINGS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import Initial from './Initial.svelte'
  import InviteMail from './InviteMail.svelte'
  import NamedRolesCard from './NamedRolesCard.svelte'
  import PersonRow from './PersonRow.svelte'
  import RoleOptions from './RoleOptions.svelte'
  import RolesCard from './RolesCard.svelte'
  import SeveralInvite from './SeveralInvite.svelte'
  import FreeBusyCard from './FreeBusyCard.svelte'
  import SharingCard from './SharingCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const id = $props.id()

  let report = $state.raw<People>()
  /** Told once: only the hash of it is kept. */
  let link = $state<string>()
  /** What was typed about whom the last link was made for. */
  let invitedAs = $state('')
  let label = $state('')
  let role = $state<Role>('member')
  let renaming = $state(false)
  let invited = $state<'one' | 'several'>('one')
  /** Off until turned on, so that a link lets in as it always did. */
  let asks = $state(false)

  async function reload(): Promise<People> {
    report = await app.ask({ type: 'people' })
    return report
  }

  // Someone may have come in, or changed, meanwhile. Only who takes care of the people is told of them.
  $effect(() => {
    void workspace
    if (app.manages) void reload().catch((error: unknown) => (asking.failure = why(error)))
  })

  const you = $derived(report?.people.find((person) => person.id === report?.you))

  function change(question: PeopleQuestion) {
    void asking.run(async () => (report = (await app.ask(question)) as People))
  }

  /** Makes a link, and asks again who waits. */
  async function make(question: Extract<PeopleQuestion, { type: 'invite' | 'inviteLink' }>) {
    return asking.run(async () => {
      link = await app.ask(question)
      if (question.type === 'inviteLink') invitedAs = report?.invitations.find((one) => one.id === question.id)?.label ?? ''
      await reload()
    })
  }

  async function invite() {
    const typed = label.trim()
    if (typed === '') return
    if (!(await make({ type: 'invite', label: typed, role, asks }))) return
    invitedAs = typed
    label = ''
  }
</script>

{#snippet invitation(one: Invitation, tone: number)}
  {const name = $derived(one.label || t.people.severalLink)}
  <li class="flex min-h-18 items-center gap-3 py-3.5 max-mid:gap-2">
    <Initial {name} {tone} />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate leading-5 font-medium">{name}</span>
      <span class="text-13 text-muted mid:truncate">
        {#if one.places > 1}{t.people.entered(one.used, one.places)} · {/if}{t.people.ends(daysBetween(now(), one.endsAt))}
      </span>
    </span>
    <Button class="flex h-9 items-center gap-2 px-3.5 max-mid:h-11" onclick={() => void make({ type: 'inviteLink', id: one.id })}>
      <Icon name={more.link} size={16} /><span class="max-mid:sr-only">{t.people.copyLink}</span>
    </Button>
    <IconButton icon="x" label={one.places > 1 ? t.people.turnOff : t.people.cancelInvite(name)} onclick={() => change({ type: 'removeInvite', id: one.id })} />
  </li>
{/snippet}

<!-- With room, what each role may do stands beside the page; without it, under the people. -->
<div class="flex min-h-0 min-w-0 flex-1 gap-3.5 max-mid:h-full">
  <SectionPage title={t.settingsPage.groups.pessoas} back={SETTINGS}>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !app.manages}
      <SharingCard />
      <FreeBusyCard />
    {:else if !report}
      {#if !asking.failure}<Spinner label={t.settingsPage.loading} />{/if}
    {:else}
      <div class="flex min-w-0 flex-col gap-3.5">
        {#each report.requests ?? [] as request, index (request.id)}
          <section class="card flex-none gap-3! rounded-3xl! p-5!" aria-label={t.people.wantsIn(request.name)}>
            <div class="flex items-center gap-3">
              <Initial name={request.name} tone={index} />
              <span class="flex min-w-0 flex-1 flex-col">
                <span class="truncate font-semibold">{t.people.wantsIn(request.name)}</span>
                <span class="text-13 text-muted">{t.people.openedLink(Math.floor((now() - request.at) / 60_000))}</span>
              </span>
            </div>
            <div class="flex flex-wrap gap-2">
              <Button look="strong" class="h-11 px-4.5" onclick={() => change({ type: 'answerJoin', id: request.id, yes: true })}>{t.people.letIn}</Button>
              <Button class="h-11 px-4.5" onclick={() => change({ type: 'answerJoin', id: request.id, yes: false })}>{t.people.turnAway}</Button>
            </div>
          </section>
        {/each}
        <section class="card flex-none gap-3! rounded-3xl! p-5!" aria-labelledby="{id}-invite">
          <h2 class="text-16 font-semibold" id="{id}-invite">{t.people.invite}</h2>
          <Segmented
            label={t.people.howMany}
            fill
            options={[
              { value: 'one', label: t.people.one },
              { value: 'several', label: t.people.several },
            ]}
            bind:value={invited}
          />
          {#if invited === 'several'}
            <SeveralInvite invitations={report.invitations} {reload} {asks} />
          {:else}
            <form
              class="flex flex-wrap gap-2"
              onsubmit={(event) => {
                event.preventDefault()
                void invite()
              }}
            >
              <input
                class="control h-12 min-w-48 flex-1 max-mid:text-16"
                aria-label={t.people.who}
                placeholder={t.people.whoPlaceholder}
                autocomplete="off"
                required
                maxlength={80}
                bind:value={label}
              />
              <Select aria-label={t.people.role} value={role} onchoose={(chosen) => (role = chosen as Role)}>
                <RoleOptions />
              </Select>
              <Button look="strong" type="submit" class="h-12 px-4.5" aria-busy={asking.busy}>{t.people.create}</Button>
            </form>
            <p class="text-13 text-muted">{t.people.lasts}</p>
            <div role="status" class="flex flex-col gap-2 empty:hidden">
              {#if link}
                <Command command={link} label={t.people.copyLink} />
                <InviteMail address={invitedAs} {link} />
                {#if !report.public}<p class="text-13 text-orange-ink">{t.people.onlyHereAt(computer.in)}</p>{/if}
              {/if}
            </div>
          {/if}
          <SwitchLine name={t.people.askFirst} help={t.people.askFirstHelp} get={() => asks} set={(on) => (asks = on)} />
          {#if !report.public && invited === 'several'}<p class="text-13 text-orange-ink">{t.people.onlyHereAt(computer.in)}</p>{/if}
          <p class="text-13 text-muted">{t.people.trustAt(computer.in)}</p>
        </section>
        <section class="card flex-none gap-3! rounded-3xl! p-5!">
          <header class="flex items-baseline gap-3">
            <h2 class="flex-1 text-16 font-semibold">{t.people.withAccess}</h2>
            <span class="text-13 text-muted">{t.people.count(report.people.length)}</span>
          </header>
          <ul class="flex flex-col divide-y divide-line border-t border-line">
            {#each report.people as person, index (person.id)}
              <PersonRow {person} you={person.id === report.you} tone={index} roles={report.roles} ask={change} onrename={() => (renaming = true)} />
            {/each}
            {#each report.invitations as one, index (one.id)}
              {@render invitation(one, report.people.length + index)}
            {/each}
          </ul>
        </section>
        {#if report.people.length > 1}
          <SharingCard />
          <FreeBusyCard />
        {/if}
        <NamedRolesCard roles={report.roles} people={report.people} agents={choosable(workspace.agents)} ask={change} />
        {#if !wide.current}<RolesCard />{/if}
      </div>
    {/if}
  </SectionPage>
  {#if wide.current && app.manages}<RolesCard class="w-100 overflow-y-auto" />{/if}
</div>

{#if renaming && you}
  {#await dialog() then { default: NameDialog }}
    <NameDialog
      title={t.people.rename}
      name={you.name}
      onclose={() => (renaming = false)}
      onsave={(name) => {
        renaming = false
        change({ type: 'rename', name })
      }}
    />
  {/await}
{/if}
