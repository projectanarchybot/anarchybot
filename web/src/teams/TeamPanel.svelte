<script lang="ts">
  import { lineOf } from '../conversation/describe'
  import { conversationWith } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Area, Block, Team, Workspace } from '../lib/protocol'
  import { AGENDA, agentHref } from '../lib/route'
  import { STATE_TINTS } from '../lib/state'
  import { changedWhen } from '../live-pages/values'
  import Blocks from '../live-pages/Blocks.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import TeamHeader from './TeamHeader.svelte'

  type Props = { workspace: Workspace; team: Team }
  let { workspace, team }: Props = $props()

  const app = useApp()
  const conversation = $derived(workspace.conversations.find((one) => one.id === team.conversationId))
  const asked = latest(() => {
    void workspace.pagesRev
    const id = team.pageId
    return () => app.ask({ type: 'livePage', id })
  })
  const page = $derived(asked.value)
  const blocks = $derived(page?.blocks ?? [])
  const of = (kinds: Block['body']['kind'][]) => blocks.filter((block) => kinds.includes(block.body.kind))
  const numbers = $derived(of(['numbers']))
  const warnings = $derived(of(['alert']))
  const aside = $derived(of(['progress']))
  const main = $derived(blocks.filter((block) => !['numbers', 'alert', 'progress', 'button'].includes(block.body.kind)))
  const seen = $derived(page && app.agent(page.agentId))

  /** Those of the team with something to say of themselves; all of them while none has. */
  const bots = $derived(app.agentsOf(conversation?.agentIds ?? []))
  const busy = $derived(bots.filter((bot) => app.stateOf(bot.id) !== 'resting' && bot.id !== page?.agentId))
  const caring = $derived(busy.length > 0 ? busy : bots)
  const saying = (id: string) => lineOf(workspace, id, app.stateOf(id), conversationWith(workspace, id)?.title) ?? t.botState[app.stateOf(id)]
  /** How far each was let to decide: chosen on the bot, and only said here. */
  const careIds = $derived(caring.map((bot) => bot.id).join())
  const trusts = latest(() => {
    const ids = careIds.split(',').filter(Boolean)
    return () => Promise.all(ids.map(async (agentId) => [agentId, await app.ask({ type: 'trust', agentId })] as const))
  })
  const limits = $derived(
    new Map(
      (trusts.value ?? []).map(([agentId, { areas }]) => [
        agentId,
        Object.entries(areas)
          .map(([area, level]) => `${t.trust.areas[area as Area]}: ${t.trust.levels[level]}`)
          .join(' · '),
      ]),
    ),
  )
  /** Those of the team let pay without asking, so that the panel does not say none pays. */
  const botIds = $derived(bots.map((bot) => bot.id).join())
  const payers = latest(() => {
    const ids = botIds.split(',').filter(Boolean)
    return () => Promise.all(ids.map(async (agentId) => (await app.ask({ type: 'payAlone', agentId })).choice && agentId))
  })
  const paying = $derived(bots.filter((bot) => payers.value?.includes(bot.id)).map((bot) => bot.name))
  const seenWhen = (at: number) => (roughNow() - at < 60_000 ? t.teams.now : changedWhen(at, roughNow()))
</script>

<main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto mid:rounded-[24px] mid:surface">
  <TeamHeader {workspace} {team} side="panel" note={page && seen ? t.teams.seen(seen.name, seenWhen(page.changedAt)) : undefined} />
  <div class="flex flex-col gap-3.5 px-7 pb-6 max-mid:px-3">
    {#if asked.failure}<Alert>{t.teams.unreadable}</Alert>{/if}
    <Blocks blocks={numbers} big />
    <Blocks blocks={warnings} {page} />
    <div class="flex flex-wrap items-start gap-3.5">
      <div class="flex min-w-0 flex-[999_1_420px] flex-col gap-3.5">
        <Blocks blocks={main} agenda={AGENDA} />
      </div>
      <div class="flex w-90 flex-auto flex-col gap-3.5 mid:flex-none">
        <Blocks blocks={aside} />
        <section class="flex flex-col gap-0.5 rounded-[24px] border border-line bg-card p-4.5">
          <h2 class="flex min-h-8 items-center text-16 font-semibold">{t.teams.care}</h2>
          <ul class="flex flex-col">
            {#each caring as bot (bot.id)}
              <li>
                <a class="flex h-15 items-center gap-3" href={agentHref(bot.id)}>
                  <Bot agent={bot} size={40} state={app.stateOf(bot.id)} />
                  <span class="flex min-w-0 flex-col">
                    <span class="truncate font-semibold">{bot.name}, {bot.role}</span>
                    <span class={['truncate text-13', STATE_TINTS[app.stateOf(bot.id)]]}>{saying(bot.id)}</span>
                    {#if limits.get(bot.id)}<span class="truncate text-13 text-muted">{limits.get(bot.id)}</span>{/if}
                  </span>
                </a>
              </li>
            {/each}
          </ul>
          {#if paying.length > 0}
            <p class="text-13 text-muted">{t.payAlone.team(list(paying))}</p>
          {:else if [...limits.values()].some(Boolean)}
            <p class="text-13 text-muted">{t.trust.pay}</p>
          {/if}
        </section>
      </div>
    </div>
  </div>
</main>
