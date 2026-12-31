<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  const confirm = later(() => import('../ui/Confirm.svelte'))
  const renameDialog = later(() => import('./RenameDialog.svelte'))
  const guestDialog = later(() => import('./GuestDialog.svelte'))
  const moveDialog = later(() => import('../folders/MoveDialog.svelte'))
  const groupDialog = lazy(() => import('./GroupDialog.svelte'))
  const apartSheet = lazy(() => import('../inside/ApartSheet.svelte'))
  // The drawings of some of its lines, which the first screen does not download.
  const moreIcons = later(() => import('../ui/moreIcons'))
</script>

<script lang="ts">
  import { narrow, unsent, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { foldersOf } from '../folders/folders'
  import { browserHref, pinsHref } from '../lib/route'
  import { loadConversing } from './loadConversing'
  import { loadLong } from './loadLong'
  import { t } from '../lib/page-texts'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import Popover from '../ui/Popover.svelte'

  type Props = {
    conversation: ConversationView
    /** Absent where the attachments are already on screen. */
    onattachments?: () => void
  }
  let { conversation, onattachments }: Props = $props()

  const app = useApp()
  // Whoever only reads knows a bot browses, and neither opens nor receives the page.
  const browses = $derived(app.participates && app.workspace?.browser && app.agentsOf(conversation.agentIds).some((agent) => agent.browses))
  const id = $props.id()
  const team = $derived(app.workspace?.teams?.some((one) => one.conversationId === conversation.id))

  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()
  let open = $state(false)
  const folders = $derived(app.workspace ? foldersOf(app.workspace) : [])
  let renaming = $state(false)
  let moving = $state(false)
  let removing = $state(false)
  let jumping = $state(false)
  let apart = $state(false)
  let grouping = $state(false)
  let extra = $state.raw<Awaited<ReturnType<typeof moreIcons>>['more']>()
  // One that keeps nothing leaves no list behind to go back to.
  const pinnable = $derived(conversation.title !== '' && (app.participates || conversation.pins.length > 0))
  /** One the server keeps has an address of its own, and can be downloaded. */
  const kept = $derived(conversation.title !== '')
  let inviting = $state(false)
  let copied = $state('')

  /** The menu goes first, so that the focus is back on its button before anything else opens. */
  function choose(then: () => void) {
    menu?.hidePopover()
    then()
  }

  function place(event: ToggleEvent) {
    open = event.newState === 'open'
    if (open) copied = ''
    if (!open || !menu || !opener) return
    void moreIcons().then((part) => (extra = part.more))
    hangUnder(menu, opener)
  }
</script>

<!-- Whoever only reads has what is read or taken away, and nothing of one that keeps nothing. -->
{#if app.participates || onattachments || kept}
  <span class="flex flex-none" bind:this={opener}>
    <IconButton
      icon="ellipsis"
      label={t.conversationMenu.more}
      look={open ? 'field' : 'outline'}
      size={narrow.current ? 44 : 40}
      popovertarget={id}
    />
  </span>
{/if}

<Popover {id} style="--width: 260px" sheet bind:element={menu} onbeforetoggle={place}>
  <ul class="flex flex-col gap-0.5">
    {#if browses}
      <MenuItem name={t.panelNames.browser} icon="globe" onclick={() => choose(() => (location.hash = browserHref(conversation.id)))} />
    {/if}
    {#if app.owns}<MenuItem name={t.panelNames.terminal} icon="squareTerminal" onclick={() => choose(() => app.showPanel('terminal'))} />{/if}
    {#if app.participates}<MenuItem name={t.panelNames.preview} icon="appWindow" onclick={() => choose(() => app.showPanel('preview'))} />{/if}
    {#if pinnable}
      <MenuItem name={t.conversationMenu.pinned} icon={extra?.pin} count={conversation.pins.length || undefined} onclick={() => choose(() => (location.hash = pinsHref(conversation.id)))} />
    {/if}
    {#if app.participates && !unsent(conversation)}
      <MenuItem name={t.conversationMenu.apart} icon={extra?.gitBranch} onclick={() => choose(() => (apart = true))} />
    {/if}
    <!-- What is done with the conversation itself comes apart from what is opened beside it. -->
    {#if onattachments}
      <MenuItem name={t.conversationMenu.attachments} icon="paperclip" count={conversation.attachments.length || undefined} ruled onclick={() => choose(onattachments)} />
    {/if}
    <!-- One still to be created has nowhere to go to. -->
    {#if !unsent(conversation)}
      <MenuItem name={t.conversationMenu.jump} icon="chevronsUpDown" ruled={!onattachments} onclick={() => choose(() => (jumping = true))} />
    {/if}
    {#if app.manages && !unsent(conversation)}
      <MenuItem name={t.inviteGuest} icon="userPlus" onclick={() => choose(() => (inviting = true))} />
    {/if}
    {#if team && app.owns}
      <MenuItem name={t.linkSystem} icon="plug" onclick={() => choose(() => (app.linking = conversation.id))} />
    {/if}
    {#if app.participates && conversation.group}
      <MenuItem name={t.inGroup.menu} icon="users" onclick={() => choose(() => (grouping = true))} />
    {/if}
    {#if app.participates}
      <MenuItem name={t.conversationMenu.rename} icon="pencil" onclick={() => choose(() => (renaming = true))} />
      {#if folders.length > 0}<MenuItem name={t.conversationMenu.keepIn} icon="folder" onclick={() => choose(() => (moving = true))} />{/if}
    {/if}
    <!-- Drawn once the menu was opened, and left there: a link taken out as it is pressed downloads nothing. -->
    {#if kept && extra}
      {#await loadConversing() then { KeptLines }}<KeptLines {conversation} {choose} oncopied={(said) => (copied = said)} />{/await}
    {/if}
    {#if app.participates}
      <MenuItem name={t.conversationMenu.remove} icon="trash" danger onclick={() => choose(() => (removing = true))} />
    {/if}
  </ul>
</Popover>
<span class="sr-only" role="status">{copied}</span>

{#if jumping && opener}
  {#await loadLong() then { JumpList }}
    <JumpList {conversation} {opener} onclose={() => (jumping = false)} />
  {/await}
{/if}
{#if grouping}
  {#await groupDialog() then { default: GroupDialog }}<GroupDialog {conversation} onclose={() => (grouping = false)} />{/await}
{/if}
{#if apart}
  {#await apartSheet() then { default: ApartSheet }}<ApartSheet {conversation} onclose={() => (apart = false)} />{/await}
{/if}
{#if inviting}
  {#await guestDialog() then { default: GuestDialog }}
    <GuestDialog {conversation} onclose={() => (inviting = false)} />
  {/await}
{/if}
{#if renaming}
  {#await renameDialog() then { default: RenameDialog }}
    <RenameDialog {conversation} onclose={() => (renaming = false)} />
  {/await}
{/if}
{#if moving}
  {#await moveDialog() then { default: MoveDialog }}
    <MoveDialog
      current={app.workspace?.conversations.find((one) => one.id === conversation.id)?.folderId}
      {folders}
      onmove={(folderId) => app.moveConversation(conversation.id, folderId)}
      onclose={() => (moving = false)}
    />
  {/await}
{/if}
{#if removing}
  {#await confirm() then { default: Confirm }}
    <Confirm
      icon="trash"
      title={t.conversationMenu.removeTitle(conversation.title)}
      text={t.conversationMenu.removeText}
      confirmLabel={t.remove}
      onconfirm={() => {
        removing = false
        app.remove(conversation)
      }}
      oncancel={() => (removing = false)}
    />
  {/await}
{/if}
