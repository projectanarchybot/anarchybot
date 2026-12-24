<script module lang="ts">
  import { later } from '../lib/lazy'

  const confirm = later(() => import('../ui/Confirm.svelte'))
  const renameDialog = later(() => import('./RenameDialog.svelte'))
  const guestDialog = later(() => import('./GuestDialog.svelte'))
  const moveDialog = later(() => import('../folders/MoveDialog.svelte'))
</script>

<script lang="ts">
  import { narrow, unsent, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { foldersOf } from '../folders/folders'
  import { browserHref } from '../lib/route'
  import { loadLong } from './loadLong'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import { hangUnder } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import type { IconName } from '../ui/icons'
  import Popover from '../ui/Popover.svelte'

  type Props = {
    conversation: ConversationView
    /** Absent where the attachments are already on screen. */
    onattachments?: () => void
  }
  let { conversation, onattachments }: Props = $props()

  const app = useApp()
  const browses = $derived(app.workspace?.browser && app.agentsOf(conversation.agentIds).some((agent) => agent.browses))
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
  let inviting = $state(false)

  /** The menu goes first, so that the focus is back on its button before anything else opens. */
  function choose(then: () => void) {
    menu?.hidePopover()
    then()
  }

  function place(event: ToggleEvent) {
    open = event.newState === 'open'
    if (!open || !menu || !opener) return
    hangUnder(menu, opener)
  }
</script>

{#snippet line(icon: IconName, name: string, chosen: () => void, extra = '')}
  <li>
    <button
      type="button"
      class={[
        'flex h-12 w-full items-center gap-3 rounded-2xl px-3.5 text-left font-medium hover:bg-field focus-visible:bg-field',
        'max-mid:h-16 max-mid:gap-4 max-mid:text-16',
        extra,
      ]}
      onclick={() => choose(chosen)}
    >
      <Icon name={icon} size={narrow.current ? 20 : 18} />
      {name}
    </button>
  </li>
{/snippet}

<!-- Whoever only reads has the attachments and the browser alone, and nothing without either. -->
{#if app.participates || onattachments || browses}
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

<Popover {id} style="--width: 224px" sheet bind:element={menu} onbeforetoggle={place}>
  <ul class="flex flex-col gap-1">
    {#if onattachments}
      {@render line('paperclip', t.conversationMenu.attachments(conversation.attachments.length), onattachments)}
    {/if}
    {#if team && app.owns}
      {@render line('plug', t.linkSystem, () => (app.linking = conversation.id))}
    {/if}
    {#if app.manages && !unsent(conversation)}
      {@render line('userPlus', t.inviteGuest, () => (inviting = true))}
    {/if}
    {#if app.owns}{@render line('squareTerminal', t.panelNames.terminal, () => app.showPanel('terminal'))}{/if}
    {#if app.participates}{@render line('appWindow', t.panelNames.preview, () => app.showPanel('preview'))}{/if}
    {#if browses}
      {@render line('globe', t.panelNames.browser, () => (location.hash = browserHref(conversation.id)))}
    {/if}
    <!-- One still to be created has nowhere to go to. -->
    {#if !unsent(conversation)}{@render line('chevronsUpDown', t.conversationMenu.jump, () => (jumping = true))}{/if}
    {#if app.participates}
      {@render line('pencil', t.conversationMenu.rename, () => (renaming = true))}
      {#if folders.length > 0}{@render line('folder', t.conversationMenu.keepIn, () => (moving = true))}{/if}
      {@render line('trash', t.conversationMenu.remove, () => (removing = true), 'text-red-ink')}
    {/if}
  </ul>
</Popover>

{#if jumping && opener}
  {#await loadLong() then { JumpList }}
    <JumpList {conversation} {opener} onclose={() => (jumping = false)} />
  {/await}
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
