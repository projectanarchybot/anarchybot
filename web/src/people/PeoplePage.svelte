<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('../ui/NameDialog.svelte'))
</script>

<script lang="ts">
  import { useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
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
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Initial from './Initial.svelte'
  import PersonRow from './PersonRow.svelte'
  import RoleOptions from './RoleOptions.svelte'
  import RolesCard from './RolesCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let report = $state.raw<People>()
  /** Told once: only the hash of it is kept. */
  let link = $state<string>()
  let label = $state('')
  let role = $state<Role>('member')
  let renaming = $state(false)

  // Someone may have come in, or changed, meanwhile.
  $effect(() => {
    void workspace
    app.ask({ type: 'people' }).then(
      (latest) => (report = latest),
      (error: unknown) => (asking.failure = why(error)),
    )
  })

  const you = $derived(report?.people.find((person) => person.id === report?.you))

  function change(question: PeopleQuestion) {
    void asking.run(async () => (report = (await app.ask(question)) as People))
  }

  /** Makes a link, and asks again who waits. */
  async function make(question: Extract<PeopleQuestion, { type: 'invite' | 'inviteLink' }>) {
    return asking.run(async () => {
      link = await app.ask(question)
      report = await app.ask({ type: 'people' })
    })
  }

  async function invite() {
    if (label.trim() === '') return
    if (await make({ type: 'invite', label: label.trim(), role })) label = ''
  }
</script>

{#snippet invitation(one: Invitation, tone: number)}
  <li class="flex min-h-18 items-center gap-3 py-3.5 max-mid:gap-2">
    <Initial name={one.label} {tone} />
    <span class="flex min-w-0 flex-1 flex-col">
      <span class="truncate leading-5 font-medium">{one.label}</span>
      <span class="text-13 text-muted mid:truncate">{t.people.ends(daysBetween(now(), one.endsAt))}</span>
    </span>
    <Button class="flex h-9 items-center gap-2 px-3.5 max-mid:h-11" onclick={() => void make({ type: 'inviteLink', id: one.id })}>
      <Icon name={more.link} size={16} /><span class="max-mid:sr-only">{t.people.copyLink}</span>
    </Button>
    <IconButton icon="x" label={t.people.cancelInvite(one.label)} onclick={() => change({ type: 'removeInvite', id: one.id })} />
  </li>
{/snippet}

<!-- With room, what each role may do stands beside the page; without it, under the people. -->
<div class="flex min-h-0 min-w-0 flex-1 gap-3.5 max-mid:h-full">
  <SectionPage title={t.settingsPage.groups.pessoas} back={SETTINGS}>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if !report}
      {#if !asking.failure}<Spinner label={t.settingsPage.loading} />{/if}
    {:else}
      <div class="flex min-w-0 flex-col gap-3.5">
        <section class="card flex-none gap-3! rounded-3xl! p-5!">
          <h2 class="text-16 font-semibold">{t.people.invite}</h2>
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
              <p class="text-13 text-muted">{t.people.send}</p>
              {#if !report.public}<p class="text-13 text-orange-ink">{app.simple ? t.plain.onlyHere : t.people.onlyHere}</p>{/if}
            {/if}
          </div>
          <p class="text-13 text-muted">{app.simple ? t.plain.trust : t.people.trust}</p>
        </section>
        <section class="card flex-none gap-3! rounded-3xl! p-5!">
          <header class="flex items-baseline gap-3">
            <h2 class="flex-1 text-16 font-semibold">{t.people.withAccess}</h2>
            <span class="text-13 text-muted">{t.people.count(report.people.length)}</span>
          </header>
          <ul class="flex flex-col divide-y divide-line border-t border-line">
            {#each report.people as person, index (person.id)}
              <PersonRow {person} you={person.id === report.you} tone={index} ask={change} onrename={() => (renaming = true)} />
            {/each}
            {#each report.invitations as one, index (one.id)}
              {@render invitation(one, report.people.length + index)}
            {/each}
          </ul>
        </section>
        {#if !wide.current}<RolesCard />{/if}
      </div>
    {/if}
  </SectionPage>
  {#if wide.current}<RolesCard class="w-100 overflow-y-auto" />{/if}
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
