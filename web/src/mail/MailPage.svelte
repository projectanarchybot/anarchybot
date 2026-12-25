<script lang="ts">
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { daysBetween } from '../lib/format'
  import { writtenAt } from '../lib/page-format'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { MailAwaited, MailHead, Workspace } from '../lib/protocol'
  import { APPS, EMAIL, LINK_ID, mailHref } from '../lib/route'
  import LinkedOffers from '../linking/LinkedOffers.svelte'
  import LinkMail from '../linking/LinkMail.svelte'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import NameDialog from '../ui/NameDialog.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import Compose from './Compose.svelte'
  import FolderMenu, { placeName, type Place } from './FolderMenu.svelte'
  import { groupMail, nameOf, type Ready } from './groups'
  import Letter from './Letter.svelte'
  import ReadyReplies from './ReadyReplies.svelte'
  import Reply from './Reply.svelte'
  import Row from './Row.svelte'
  import RuleDialog from './RuleDialog.svelte'
  import Rules from './Rules.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  // Derived, so that only another revision asks again.
  const rev = $derived(workspace.mailRev)
  const linked = $derived(app.linked.mail)

  const accounts = latest(() => {
    void rev
    return linked ? () => app.ask({ type: 'mailAccounts' }) : undefined
  })
  let place = $state<Place>('inbox')
  const inbox = latest(() => {
    void rev
    const at = place
    const question = {
      type: 'mailList' as const,
      // What is being written is shown beside what it answers, which is in the inbox.
      ...(at === 'starred' && { starred: true }),
      ...(at === 'sent' && { sent: true }),
      ...(at.startsWith('folder:') && { folder: placeName(at) }),
    }
    return linked ? () => app.ask(question) : undefined
  })
  const drafts = latest(() => {
    void rev
    return linked ? () => app.ask({ type: 'mailDrafts' }) : undefined
  })
  const awaited = latest(() => {
    void rev
    return linked ? () => app.ask({ type: 'mailAwaited' }) : undefined
  })

  let account = $state<string>()
  let search = $state<string>()
  let showNewsletters = $state(false)
  let closed = $state(false)
  let composing = $state(false)
  let moving = $state(false)
  let leaving = $state.raw<MailHead[]>()
  let ruling = $state(false)
  /** The sender a new rule begins with. */
  let newRule = $state<string>()
  /** What was just put away, while it can be undone. */
  let sorted = $state<string>()
  /** An account was just linked, and what bots can do with it is offered this once. */
  let offering = $state(false)

  const list = $derived(accounts.value ?? [])
  const messages = $derived(inbox.value?.messages ?? [])
  const groups = $derived(groupMail(messages, drafts.value ?? [], awaited.value ?? [], { account, search }))
  const inInbox = $derived(place === 'inbox')

  const routeId = $derived(app.route.page === 'email' ? app.route.id : undefined)
  /** On a wide screen, the first reply that waits is open until it is closed. */
  const chosen = $derived(routeId ?? (narrow.current || closed || offering || !inInbox ? undefined : groups.ready[0]?.draft.id))
  // What is new is seen by being here.
  $effect(() => {
    if (app.newMail) void app.ask({ type: 'mailSeen' }).catch(() => {})
  })
  // Opening a message answers the offer too.
  $effect(() => {
    if (routeId !== undefined && routeId !== LINK_ID) offering = false
  })
  const draft = $derived(drafts.value?.find((one) => one.id === chosen || one.answers === chosen))
  const messageId = $derived(draft ? draft.answers : messages.some((one) => one.id === chosen) ? chosen : undefined)
  const head = $derived(messages.find((one) => one.id === messageId))

  const opened = latest(() => {
    void rev
    const id = messageId
    return linked && id !== undefined ? () => app.ask({ type: 'mailMessage', id }) : undefined
  })
  const message = $derived(opened.value?.id === messageId ? opened.value : undefined)

  type Line =
    | { id: string; kind: 'title'; title: string }
    | { id: string; kind: 'ready'; ready: Ready }
    | { id: string; kind: 'waiting'; awaited: MailAwaited }
    | { id: string; kind: 'arrived'; head: MailHead }
    | { id: string; kind: 'newsletters' }

  const rows = $derived.by(() => {
    const all: Line[] = []
    const group = (key: keyof typeof t.mailPage.groups, items: Line[]) => {
      if (items.length > 0) all.push({ id: key, kind: 'title', title: t.mailPage.groups[key] }, ...items)
    }
    group(
      'ready',
      (inInbox || place === 'drafts' ? groups.ready : []).map((ready) => ({ id: `draft ${ready.draft.id}`, kind: 'ready', ready })),
    )
    if (place === 'drafts') return all
    if (!inInbox) {
      // Elsewhere nothing is folded away, and nothing is set apart.
      const found = [...groups.arrived, ...groups.newsletters].sort((a, b) => b.at - a.at)
      return found.map((one): Line => ({ id: one.id, kind: 'arrived', head: one }))
    }
    group(
      'waiting',
      groups.waiting.map((one) => ({ id: `waiting ${one.accountId} ${one.messageId}`, kind: 'waiting', awaited: one })),
    )
    const shown = showNewsletters ? [...groups.arrived, ...groups.newsletters] : groups.arrived
    group(
      'arrived',
      shown.map((one) => ({ id: one.id, kind: 'arrived', head: one })),
    )
    if (groups.newsletters.length > 0 && !showNewsletters) all.push({ id: 'newsletters', kind: 'newsletters' })
    return all
  })

  const menu = $derived(
    head && app.participates
      ? [
          { name: t.mailPage.archive, chosen: () => void sort('archive') },
          { name: t.mailPage.move, chosen: () => (moving = true) },
          { name: head.starred ? t.mailPage.unstar : t.mailPage.star, chosen: () => void star(head) },
          { name: t.mailPage.separate, chosen: () => (newRule = head.from.address) },
          ...(head.unsubscribe ? [{ name: t.mailPage.leaveOne, chosen: () => (leaving = [head]) }] : []),
        ]
      : [],
  )

  function close() {
    closed = true
    if (routeId !== undefined) location.hash = EMAIL
  }

  async function sort(to: string) {
    const id = messageId!
    if (!(await doing.run(() => app.ask({ type: 'sortMail', ids: [id], to })))) return
    sorted = to === 'archive' ? t.mailPage.archived : t.mailPage.moved(to)
    close()
  }

  const star = (one: MailHead) => doing.run(() => app.ask({ type: 'starMail', id: one.id, on: !one.starred }))

  async function undo() {
    if (await doing.run(() => app.ask({ type: 'undoMailSort' }))) sorted = undefined
  }

  async function leave(heads: MailHead[]) {
    leaving = undefined
    await doing.run(async () => {
      for (const one of heads) await app.ask({ type: 'unsubscribeMail', id: one.id })
    })
  }

  /** Makes a draft and opens it. */
  async function write(of: { replyTo: string; text?: string } | { follows: string; text: string }) {
    await doing.run(async () => {
      const made = await app.ask({ type: 'putMailDraft', draft: of })
      closed = false
      location.hash = mailHref(made.id)
    })
  }

  const subject = $derived(head?.subject ?? draft?.subject)
</script>

{#snippet row(one: Line)}
  {#if one.kind === 'title'}
    <h2 class="flex h-11 items-end px-3.5 pb-1.5 text-13 font-medium text-muted max-mid:px-0">{one.title}</h2>
  {:else if one.kind === 'ready'}
    {const { draft, answered } = $derived(one.ready)}
    <Row
      name={answered ? answered.from.name || answered.from.address : nameOf(draft.to[0] ?? '')}
      subject={answered?.subject ?? draft.subject}
      time={writtenAt(answered?.at ?? draft.changedAt, roughNow(), true)}
      chosen={!narrow.current && chosen !== undefined && (chosen === draft.id || chosen === draft.answers)}
      href={mailHref(draft.id)}
    >
      {#snippet end()}
        {#if draft.agentId}<Bot agent={app.agent(draft.agentId)} size={32} state="waiting" />{/if}
      {/snippet}
    </Row>
  {:else if one.kind === 'waiting'}
    {const sent = $derived(one.awaited)}
    <Row
      name={sent.name || sent.recipient}
      subject={t.mailPage.since(sent.subject, daysBetween(sent.sentAt, roughNow()))}
      time={writtenAt(sent.sentAt, roughNow(), true)}
    >
      {#snippet end()}
        {#if app.participates}
          <Button class="h-10 px-4" onclick={() => void write({ follows: sent.messageId, text: t.mailPage.chaseText })}>{t.mailPage.chase}</Button>
        {/if}
      {/snippet}
    </Row>
  {:else if one.kind === 'arrived'}
    <Row
      name={one.head.from.name || one.head.from.address}
      subject={one.head.subject}
      time={writtenAt(one.head.at, roughNow(), true)}
      chosen={!narrow.current && chosen === one.head.id}
      href={mailHref(one.head.id)}
    />
  {:else}
    <div class="flex h-16 items-center gap-3 rounded-[20px] border border-line px-4">
      <Icon name={more.archive} class="flex-none text-muted" />
      <button type="button" class="h-11 min-w-0 flex-1 truncate text-left" onclick={() => (showNewsletters = true)}>
        {t.mailPage.newsletters(groups.newsletters.length)}
      </button>
      {#if app.participates}
        <Button class="h-10 px-4" onclick={() => (leaving = groups.newsletters)}>{t.mailPage.leaveThem}</Button>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet pill(id: string | undefined, name: string)}
  <Button look={account === id ? 'strong' : 'outline'} class="h-10 px-4 max-mid:h-11" aria-pressed={account === id} onclick={() => (account = id)}>
    {name}
  </Button>
{/snippet}

{#snippet actions()}
  <div class="flex items-center gap-2.5">
    <IconButton
      icon="search"
      label={t.mailPage.search}
      size={44}
      look="outline"
      pressed={search !== undefined}
      onclick={() => (search = search === undefined ? '' : undefined)}
    />
    {#if app.participates}
      {#if narrow.current}
        <IconButton icon="plus" label={t.mailPage.write} size={44} look="strong" onclick={() => (composing = true)} />
      {:else}
        <Button look="strong" class="flex h-11 items-center gap-2 px-4.5" onclick={() => (composing = true)}>
          <Icon name="pencil" size={16} />{t.mailPage.write}
        </Button>
      {/if}
    {/if}
  </div>
{/snippet}

{#snippet reply()}
  {#if draft}
    {#key draft.id}<Reply {draft} onsent={close} />{/key}
  {:else if head && app.participates}
    {#if choosable(workspace.agents).length > 0}
      {#key head.id}<ReadyReplies id={head.id} onpick={(text) => void write({ replyTo: head.id, text })} />{/key}
    {:else}
      <Button class="h-12 flex-none" onclick={() => void write({ replyTo: head.id })}>{t.mailPage.reply}</Button>
    {/if}
  {/if}
{/snippet}

{#snippet linkAnother()}
  <Button look="quiet" class="h-11 px-3.5" onclick={() => (location.hash = mailHref(LINK_ID))}>{t.mailPage.linkAnother}</Button>
{/snippet}

{#snippet page()}
  <SectionPage app="email" back={narrow.current ? APPS : undefined} aside={actions} close>
    <div class="flex h-full flex-col gap-1.5 mid:-mx-3.5">
      <div class="flex flex-none gap-2 overflow-x-auto pb-1.5 mid:px-3.5" role="group" aria-label={t.mailPage.accounts}>
        <FolderMenu
          {place}
          name={list.length > 1 ? t.mailPage.all : t.mailPage.inbox}
          drafts={drafts.value?.length ?? 0}
          all={account === undefined}
          onall={() => (account = undefined)}
          onchoose={(chosen) => ((place = chosen), close())}
          onrules={() => (ruling = true)}
        />
        {#if list.length > 1}
          {#each list as one (one.id)}{@render pill(one.id, one.name)}{/each}
        {/if}
      </div>
      {#if search !== undefined}
        <div class="flex-none mid:px-3.5">
          <!-- svelte-ignore a11y_autofocus (it was just asked for) -->
          <input class="control h-11 max-mid:text-16" type="search" aria-label={t.mailPage.searchLabel} autofocus bind:value={search} />
        </div>
      {/if}
      {#if inbox.failure || doing.failure}<Alert>{inbox.failure ?? doing.failure}</Alert>{/if}
      {#if inbox.value?.failed.length}<Alert>{t.mailPage.failed(inbox.value.failed.join(', '))}</Alert>{/if}
      {#if sorted}
        <p class="flex flex-none items-center gap-3 px-3.5" role="status">
          {sorted}
          <Button look="quiet" class="h-11 px-2" onclick={() => void undo()}>{t.mailPage.undo}</Button>
        </p>
      {/if}
      {#if inbox.value && rows.length === 0}
        <p class="px-3.5 py-6 text-muted">{search ? t.mailPage.nothingFound : t.mailPage.nothing}</p>
      {/if}
      <WindowedList items={rows} label={t.apps.email} gap={2} {row} after={linkAnother} />
    </div>
  </SectionPage>
{/snippet}

{#if app.route.page === 'email' && (routeId === LINK_ID || !linked)}
  <!-- Without a bot there is nobody to do any of it. -->
  <LinkMail accounts={list} onlinked={() => (offering = choosable(workspace.agents).length > 0)} />
{:else if narrow.current && offering}
  <LinkedOffers app="email" {workspace} ondone={() => (offering = false)} />
{:else if narrow.current && routeId !== undefined && subject !== undefined}
  <Letter {subject} {message} {menu} back={EMAIL} onclose={close} {reply} />
{:else}
  {@render page()}
  {#if !narrow.current}
    {#if offering && chosen === undefined}
      <LinkedOffers app="email" {workspace} class="w-80 wide:w-110" ondone={() => (offering = false)} />
    {:else if subject !== undefined && chosen !== undefined}
      <Letter {subject} {message} {menu} back={EMAIL} onclose={close} {reply} />
    {:else}
      <aside class="flex w-80 flex-none items-center justify-center rounded-[24px] surface p-6 text-muted wide:w-110">{t.mailPage.choose}</aside>
    {/if}
  {/if}
{/if}

{#if composing && list.length > 0}
  <Compose accounts={list} {account} onclose={() => (composing = false)} />
{/if}

{#if moving}
  <NameDialog
    title={t.mailPage.folder}
    onclose={() => (moving = false)}
    onsave={(folder) => {
      moving = false
      void sort(folder)
    }}
  />
{/if}

{#if ruling}
  <Rules
    onnew={() => {
      ruling = false
      newRule = ''
    }}
    onclose={() => (ruling = false)}
  />
{/if}

{#if newRule !== undefined}
  <RuleDialog sender={newRule} onclose={() => (newRule = undefined)} />
{/if}

{#if leaving}
  {const heads = $derived(leaving)}
  <Confirm
    icon="mail"
    title={heads.length === 1 && !heads[0]!.newsletter ? t.mailPage.leaveOneTitle(heads[0]!.from.name) : t.mailPage.leaveTitle(heads.length)}
    text={t.mailPage.leaveText}
    confirmLabel={t.mailPage.leaveConfirm}
    onconfirm={() => void leave(heads)}
    oncancel={() => (leaving = undefined)}
  />
{/if}
