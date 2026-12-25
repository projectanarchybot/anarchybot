<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { SkillCard } from '../lib/protocol'
  import { newId, skillHref } from '../lib/route'
  import { r } from '../ready/words'
  import { s } from '../shop/words'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import LockNote from '../ui/LockNote.svelte'
  import Tag from '../ui/Tag.svelte'
  import { draftFromStore, keptOf, type StoreSkill } from './store'

  /** Those of our own that the store gives. None comes added: each is added by a touch, for the bots chosen. */
  type Props = { list: StoreSkill[]; kept: SkillCard[]; /** Shows all of them from the start. */ whole?: boolean }
  let { list, kept, whole = false }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const FIRST = 5

  let all = $state(false)
  let adding = $state.raw<StoreSkill>()
  let agentIds = $state<string[]>([])
  const shown = $derived(whole || all ? list : list.slice(0, FIRST))

  function choose(skill: StoreSkill): void {
    agentIds = []
    adding = skill
  }

  const put = () =>
    void asking.run(async () => {
      await app.ask({ type: 'putSkill', skill: draftFromStore(adding!, newId(), $state.snapshot(agentIds)) })
      adding = undefined
    })
</script>

<section class="flex flex-col gap-3">
  <div class="flex min-h-9 items-center justify-between gap-3">
    <h2 class="text-16 font-semibold">{s.fromStore}</h2>
    {#if shown.length < list.length}
      <button type="button" class="flex h-9 items-center rounded-full px-2 font-medium text-muted max-mid:h-11" aria-label={s.seeAllOf(s.fromStore)} onclick={() => (all = true)}>{s.seeAll}</button>
    {/if}
  </div>
  <ul class="grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
    {#each shown as skill (skill.key)}
      {const mine = $derived(keptOf(skill, kept))}
      <li class="flex min-h-17 min-w-0 items-center gap-3 rounded-[20px] border border-line bg-card px-3">
        <IconTile icon={skill.icon} tone={skill.tone} size={42} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate font-semibold" title={skill.name}>{skill.name}</span>
          <span class="truncate text-13 text-muted" title={skill.about}>{skill.about}</span>
        </span>
        {#if mine}
          <a class="flex min-h-11 items-center" href={skillHref(mine.id)}><Tag tone="green"><Icon name="check" size={14} />{r.owned}</Tag></a>
        {:else if app.participates}
          <Button class="h-10 px-4 max-mid:h-11" aria-label={r.putNamed(skill.name)} onclick={() => choose(skill)}>{r.put}</Button>
        {/if}
      </li>
    {/each}
  </ul>
</section>

{#if adding}
  <Ask title={adding.name} onclose={() => (adding = undefined)} accept={{ label: r.put, asking, run: agentIds.length > 0 ? put : undefined }}>
    <p class="text-muted">{adding.about}</p>
    <AgentToggles label={t.skills.usedBy} bind:agentIds />
    <LockNote text={r.nothingNew} />
  </Ask>
{/if}
