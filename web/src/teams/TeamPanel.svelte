<script lang="ts">
  import { lineOf } from '../conversation/describe'
  import { conversationWith } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Area, Block, Team, Workspace } from '../lib/protocol'
  import { AGENDA, CHATS, agentHref, meetingHref } from '../lib/route'
  import { STATE_TINTS } from '../lib/state'
  import { changedWhen } from '../live-pages/values'
  import Blocks from '../live-pages/Blocks.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { iconNamed } from '../ui/named'
  import TeamTabs from './TeamTabs.svelte'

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
  const seenWhen = (at: number) => (roughNow() - at < 60_000 ? t.teams.now : changedWhen(at, roughNow()))
</script>

<main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto mid:rounded-[24px] mid:surface">
  <header class="flex flex-none flex-wrap items-center gap-3.5 px-7 pt-5.5 pb-3 max-mid:px-3 max-mid:pt-3">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={CHATS} />{/if}
    <IconTile icon={iconNamed(team.icon)} tone={team.color} size={48} />
    <div class="min-w-40 flex-1">
      <h1 class="truncate text-22 font-semibold max-mid:text-18">{conversation?.title}</h1>
      {#if page && seen}
        <p class="truncate text-13 text-muted">{t.teams.seen(seen.name, seenWhen(page.changedAt))}</p>
      {/if}
    </div>
    <TeamTabs conversationId={team.conversationId} value="panel" />
    {#if app.participates}
      <a class="flex h-11 flex-none items-center gap-2 rounded-full bg-strong px-4.5 font-medium text-on-strong" href={meetingHref(team.conversationId)}>
        <Icon name={more.phone} size={16} />{t.teams.meet}
      </a>
    {/if}
  </header>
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
          {#if [...limits.values()].some(Boolean)}<p class="text-13 text-muted">{t.trust.pay}</p>{/if}
        </section>
      </div>
    </div>
  </div>
</main>
