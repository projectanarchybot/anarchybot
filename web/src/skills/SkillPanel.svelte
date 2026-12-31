<script lang="ts">
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { changedBy } from '../lib/author'
  import { now } from '../lib/clock.svelte'
  import { since } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import type { Skills, Workspace } from '../lib/protocol'
  import { skillHref, SKILLS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Tabs from '../shell/Tabs.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Tag from '../ui/Tag.svelte'
  import SkillExamples from './SkillExamples.svelte'
  import Suggestion from './Suggestion.svelte'
  import UsersDialog from './UsersDialog.svelte'

  type Props = { workspace: Workspace; overview: Skills; id: string }
  let { workspace, overview, id }: Props = $props()

  const app = useApp()
  const restoring = new Asking()
  let choosing = $state(false)

  const card = $derived(overview.skills.find((one) => one.id === id))
  /** The one of a skill that does not exist yet is chosen by its own id. */
  const proposals = $derived(overview.proposals.filter((one) => (one.skillId ?? one.id) === id))
  const name = $derived(card?.name ?? proposals[0]?.name)
  const exists = $derived(card !== undefined)

  const loaded = latest(() => {
    void workspace.skillsRev
    return exists ? () => app.ask({ type: 'skill', id }) : undefined
  })
  const past = latest(() => {
    void workspace.skillsRev
    return exists ? () => app.ask({ type: 'skillVersions', id }) : undefined
  })
  const skill = $derived(loaded.value)
  const versions = $derived(skill ? [skill, ...(past.value ?? [])] : [])
</script>

<svelte:element
  this={wide.current ? 'aside' : 'main'}
  class="flex min-h-0 min-w-0 flex-col max-mid:h-full max-mid:w-full max-wide:flex-1 mid:overflow-hidden mid:rounded-[24px] mid:surface wide:w-[438px] wide:flex-none"
  aria-label={name ?? t.skills.title}
>
  <header class="flex flex-none items-start gap-3 px-5 pt-5 pb-3 max-mid:px-4 max-mid:pt-3">
    <div class="min-w-0 flex-1">
      <svelte:element this={wide.current ? 'h2' : 'h1'} class="text-18 font-semibold [overflow-wrap:anywhere]">{name ?? t.skills.missing}</svelte:element>
      {#if card}
        <p class="text-13 text-muted">{t.skills.used(card.uses)}</p>
        {#if card.usedAt !== undefined}<p class="text-13 text-muted">{t.prepared.lastUse(since(card.usedAt, now()))}</p>{/if}
      {/if}
    </div>
    <IconButton icon="x" label={t.close} size={narrow.current ? 44 : 40} href={SKILLS} />
  </header>

  <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 pb-4 max-mid:px-4">
    {#if loaded.failure}<Alert>{loaded.failure}</Alert>{/if}
    {#if restoring.failure}<Alert>{restoring.failure}</Alert>{/if}
    {#each proposals as proposal (proposal.id)}
      {#if !proposal.skillId || skill}<Suggestion {proposal} {skill} />{/if}
    {/each}
    {#if skill}
      {#if app.participates}
        <Button class="h-11 flex-none" onclick={() => (choosing = true)}>{t.prepared.who}</Button>
      {/if}
      <section class="flex flex-col gap-1">
        <h3 class="font-medium">{t.skills.versions}</h3>
        <ul class="flex flex-col">
          {#each versions as one (one.version)}
            {const [who, when] = $derived(changedBy(app, one.agentId, one.at, now(), t.you))}
            <li class="flex min-h-11 items-center gap-3">
              <span class="font-medium">{t.skills.version(one.version)}</span>
              <span class="min-w-0 flex-1 truncate text-right text-13 text-muted">{who}, {when}</span>
              {#if one === skill}
                <Tag tone="green">{t.skills.inUse}</Tag>
              {:else if app.participates}
                <Button
                  look="quiet"
                  class="h-9 px-2"
                  aria-label={t.skills.goBackTo(one.version)}
                  onclick={() => void restoring.run(() => app.ask({ type: 'restoreSkillVersion', id, version: one.version }))}
                >
                  {t.skills.goBack}
                </Button>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
      <SkillExamples skillId={skill.id} revision={workspace.skillsRev} />
    {/if}
  </div>

  {#if card}
    <div class="flex-none px-5 pt-2 pb-5 max-mid:px-4 max-mid:pb-2">
      <Button class="h-10 w-full" onclick={() => (location.hash = skillHref(id, 'open'))}>{t.skills.open}</Button>
    </div>
  {/if}
  {#if narrow.current}<Tabs />{/if}
  {#if choosing && card}<UsersDialog {workspace} {id} name={card.name} using={card.agentIds} onclose={() => (choosing = false)} />{/if}
</svelte:element>
