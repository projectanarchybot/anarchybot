<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { usd } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { answersWith } from '../lib/page-agents'
  import { t } from '../lib/page-texts'
  import { why } from '../lib/refusal'
  import {
    agentHref,
    agentPartHref,
    CHATS,
    livePageHref,
    madeHref,
    notesHref,
    PAGES,
    settingsHref,
    SKILLS,
    subjectsHref,
    tablesHref,
    USAGE,
  } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RemoveBot from '../agents/RemoveBot.svelte'
  import TakeAlong from '../sharing/TakeAlong.svelte'
  import DetailGroup from './DetailGroup.svelte'
  import type { Group, Line } from './details'
  import FoldersDialog from './FoldersDialog.svelte'
  import ModelDialog from './ModelDialog.svelte'
  import NoticeDialog from './NoticeDialog.svelte'
  import SubjectNotes from './SubjectNotes.svelte'
  import { subjectsOf } from './subjects'

  /**
   * What a bot is, knows, does and holds to, each line leading to the place that exists for it. `conversationId`: the one
   * it was opened from.
   */
  let { agentId, conversationId, onclose }: { agentId: string; conversationId: string; onclose: () => void } = $props()

  const app = useApp()
  const agent = $derived(app.agent(agentId))
  // Taking it elsewhere and removing it are for who may change it.
  const mayChange = $derived(app.participates && !agent.useOnly)
  const profile = latest(() => {
    const id = agentId
    return () => app.ask({ type: 'profile', agentId: id })
  })
  const rules = latest(() => {
    const id = agentId
    return () => app.ask({ type: 'botRules', agentId: id })
  })
  const routines = latest(() => {
    void app.workspace?.routinesRev
    return () => app.ask({ type: 'routines' })
  })
  const made = latest(() => {
    const id = agentId
    return () => app.ask({ type: 'madeBy', agentId: id })
  })
  const memory = latest(() => {
    void app.workspace?.memoryRev
    return () => app.ask({ type: 'memory' })
  })
  const tables = latest(() => {
    void app.workspace?.tablesRev
    const id = agentId
    return () => app.ask({ type: 'tables', agentId: id })
  })
  // The choices about limits, which only whoever owns the server has.
  if (app.owns) app.change({ type: 'settings' }).catch(() => {})

  /** Changed here, until the server is asked again. */
  let kept = $state<{ folders?: string[]; about?: 'all' | 'waiting' | 'nothing' }>({})
  const folders = $derived(kept.folders ?? rules.value?.folders)
  const about = $derived(kept.about ?? rules.value?.about)
  let choosing = $state<'model' | 'folders' | 'about' | 'taking' | 'removing'>()
  let failure = $state<string>()

  // Removed here or elsewhere, there is nothing left to tell of it.
  $effect(() => {
    if (agent.removed) onclose()
  })

  const lastPart = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path
  const count = (value?: number) => (value === undefined || value === 0 ? undefined : String(value))
  const ifLimit = $derived.by(() => {
    const settings = app.settings
    if (!settings) return undefined
    const { autoSwitch, autoWait } = settings.choices
    if (autoSwitch) return t.inside.ifLimitNames.switch
    return autoWait ? t.inside.ifLimitNames.wait : t.inside.ifLimitNames.ask
  })

  const head = $derived<Line[]>([
    {
      icon: more.cpu,
      tone: 'violet',
      name: t.inside.model,
      value: answersWith(agent, app.workspace),
      onclick: () => (choosing = 'model'),
    },
    { icon: more.repeat, tone: 'blue', name: t.inside.ifLimit, value: ifLimit, href: app.owns ? settingsHref('limite') : undefined },
  ])
  const knows = $derived<Line[]>([
    {
      icon: more.fileText,
      tone: 'blue',
      name: t.inside.instructions,
      value: profile.value?.instructions.trim() ? t.inside.pageCount(Math.ceil(profile.value.instructions.length / 3000)) : undefined,
      href: agentPartHref(agentId, 'instructions'),
    },
    { icon: 'bookHeart', tone: 'pink', name: t.inside.memory, value: count(memory.value?.notes.find((one) => one.agentId === agentId)?.count), href: notesHref(agentId) },
    { icon: 'sparkle', tone: 'violet', name: t.inside.skills, value: count(profile.value?.tools.skills.length), href: app.advanced ? agentPartHref(agentId, 'skills') : SKILLS },
    { icon: 'folder', tone: 'yellow', name: t.inside.files, value: count(made.value?.filter((one) => one.kind !== 'page').length), href: madeHref(agentId) },
    { icon: 'layoutGrid', tone: 'green', name: t.inside.tables, value: count(tables.value?.length), href: tablesHref(agentId) },
  ])
  const pages = $derived(made.value?.filter((one) => one.kind === 'page') ?? [])
  const does = $derived<Line[]>([
    // On a computer the subjects are in the menu of the name.
    ...(narrow.current
      ? [{ icon: more.messages, tone: 'green' as const, name: t.inside.subjects, value: count(subjectsOf(app.workspace?.conversations ?? [], agentId).count), href: subjectsHref(agentId) }]
      : []),
    { icon: 'alarmClock', tone: 'blue', name: t.inside.routines, value: count(routines.value?.list.filter((one) => one.agentId === agentId).length), href: agentPartHref(agentId, 'routines') },
    { icon: 'appWindow', tone: 'violet', name: t.inside.pages, value: count(pages.length), href: pages.length === 1 ? livePageHref(pages[0]!.id) : PAGES },
    { icon: 'wallet', tone: 'green', name: t.inside.spent, value: usd(agent.spentUsd ?? 0, agent.spentEstimated), href: USAGE },
    ...(mayChange ? [{ icon: more.externalLink, tone: 'orange' as const, name: t.inside.takeAlong, onclick: () => (choosing = 'taking') }] : []),
  ])
  const holds = $derived<Line[]>([
    {
      icon: 'shield',
      tone: 'green',
      name: t.inside.before,
      value: profile.value && (app.advanced ? t.form.autonomyNames : t.form.beforeNames)[profile.value.autonomy],
      href: agentPartHref(agentId, 'autonomy'),
    },
    {
      icon: 'folder',
      tone: 'yellow',
      name: t.inside.folders,
      value: folders && (folders.length === 0 ? t.inside.anyFolder : folders.length === 1 ? t.inside.onlyFolder(lastPart(folders[0]!)) : t.inside.someFolders(folders.length)),
      onclick: app.owns && folders ? () => (choosing = 'folders') : undefined,
    },
    { icon: 'bell', tone: 'orange', name: t.inside.about, value: about && t.inside.aboutNames[about], onclick: about ? () => (choosing = 'about') : undefined },
    { icon: 'settings', tone: 'blue', name: t.inside.advanced, href: agentHref(agentId) },
  ])
  const groups = $derived<Group[]>([
    { title: t.inside.head, lines: head },
    { title: t.inside.knows, lines: knows },
    { title: t.inside.does, lines: does },
    { title: t.inside.rules, lines: holds },
  ])

  async function remove() {
    choosing = undefined
    try {
      await app.ask({ type: 'removeAgent', agentId })
      onclose()
      location.hash = CHATS
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<div class="flex min-h-0 flex-col gap-1 overflow-y-auto px-3.5 pt-1 pb-4 mid:p-4">
  {#if narrow.current}
    <div class="flex flex-none items-center gap-4 rounded-[22px] bg-field p-3.5">
      <span class="relative flex size-21 flex-none items-center justify-center">
        <Bot {agent} size={76} state="listening" />
        <a class="absolute right-0 bottom-0 flex size-8 items-center justify-center rounded-full bg-strong text-on-strong" href={agentHref(agentId)} aria-label={t.inside.editBot}>
          <Icon name="pencil" size={15} />
        </a>
      </span>
      <div class="min-w-0 flex-1">
        <h2 class="truncate text-22 font-semibold">{agent.name}</h2>
        <p class="truncate text-muted">{agent.role}</p>
      </div>
    </div>
  {:else}
    <div class="flex flex-none items-center gap-2.5">
      <Bot {agent} size={56} state="listening" />
      <div class="min-w-0 flex-1">
        <h2 class="truncate text-18 font-semibold">{agent.name}</h2>
        <p class="truncate text-13 text-muted">{agent.role}</p>
      </div>
      <IconButton icon="pencil" label={t.inside.editBot} look="field" iconSize={16} href={agentHref(agentId)} />
      <IconButton icon="x" label={t.close} iconSize={18} onclick={onclose} />
    </div>
  {/if}
  {#if profile.failure ?? rules.failure ?? failure}<Alert>{profile.failure ?? rules.failure ?? failure}</Alert>{/if}
  <SubjectNotes {conversationId} />
  {#each groups as group (group.title)}
    <DetailGroup {...group} />
  {/each}
  {#if mayChange}
    <button type="button" class="mt-2 flex h-13.5 flex-none items-center gap-3 rounded-[22px] bg-field px-4 text-left text-16 font-medium text-red-ink mid:h-11 mid:text-14" onclick={() => (choosing = 'removing')}>
      <Icon name="trash" size={20} />{t.form.removeConfirm(agent.name)}
    </button>
  {/if}
</div>

{#if choosing === 'model'}
  <ModelDialog {agentId} name={agent.name} {conversationId} onclose={() => (choosing = undefined)} />
{:else if choosing === 'folders' && folders}
  <FoldersDialog {agentId} name={agent.name} {folders} onsaved={(saved) => (kept = { ...kept, folders: saved })} onclose={() => (choosing = undefined)} />
{:else if choosing === 'about' && about}
  <NoticeDialog {agentId} {about} onchosen={(chosen) => (kept = { ...kept, about: chosen })} onclose={() => (choosing = undefined)} />
{:else if choosing === 'taking'}
  <TakeAlong {agentId} name={agent.name} onclose={() => (choosing = undefined)} />
{:else if choosing === 'removing'}
  <RemoveBot name={agent.name} onconfirm={() => void remove()} oncancel={() => (choosing = undefined)} />
{/if}
