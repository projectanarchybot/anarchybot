<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only when chosen in the menu.
  const noting = lazy(() => import('../noting/session.svelte'))
  const voiceDialog = lazy(() => import('../voice/VoiceDialog.svelte'))
  const usePicker = lazy(() => import('./UsePicker.svelte'))
  const roomSheet = lazy(() => import('./RoomSheet.svelte'))
  const voteDialog = lazy(() => import('./VoteDialog.svelte'))
  const screenPiece = lazy(() => import('../conversation/ScreenPiece.svelte'))
</script>

<script lang="ts">
  import { narrow, touch, unsent, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Room } from '../lib/protocol'
  import { hangOver } from '../ui/hang'
  import IconButton from '../ui/IconButton.svelte'
  import MenuItem from '../ui/MenuItem.svelte'
  import { more } from '../ui/moreIcons'
  import Popover from '../ui/Popover.svelte'
  import Ring from './Ring.svelte'
  import { percentOf } from './room'

  type Props = {
    conversation: ConversationView
    /** Opens the picker of files of this device. Absent where nothing can be attached. */
    pick?: (accept?: string, camera?: boolean) => void
    /** Takes what was made here to be attached. Absent as `pick` is. */
    add?: (files: File[]) => void
  }
  let { conversation, pick, add }: Props = $props()

  const app = useApp()
  const id = $props.id()

  let menu = $state<HTMLElement>()
  let opener = $state<HTMLElement>()
  let room = $state.raw<Room | null>(null)
  let camera = $state(false)
  let choosing = $state<'use' | 'conversation'>()
  let looking = $state(false)
  let cropping = $state(false)
  let voting = $state(false)
  // Among several bots, where what is said is kept.
  const votable = $derived(app.participates && conversation.agentIds.length > 1 && conversation.title !== '' && !unsent(conversation))
  // Where the screen can be shared, which a phone does not do.
  const screens = $derived(!touch.current && navigator.mediaDevices !== undefined && 'getDisplayMedia' in navigator.mediaDevices)
  let turningOn = $state(false)
  // Never where nothing is kept, nor beside a call or another meeting being noted.
  const notable = $derived(
    app.voice !== undefined && app.participates && conversation.title !== '' && !unsent(conversation) && !app.notetaking && !app.call && !app.phone.ongoing,
  )

  /** The menu goes first, so that the focus is back on its button before anything else opens. */
  function choose(then: () => void) {
    menu?.hidePopover()
    then()
  }

  function note() {
    if (app.voice !== 'on') return void (turningOn = true)
    void noting().then(({ NotingSession }) => NotingSession.start(app, conversation.id))
  }

  function opening(event: ToggleEvent) {
    if (event.newState !== 'open' || !menu || !opener) return
    // There before the touch, which the sound of the screen has to follow at once.
    if (notable) void noting()
    hangOver(menu, opener)
    if (!unsent(conversation)) {
      // Where the size is not known, or cannot be asked, the line is not there.
      app.ask({ type: 'room', conversationId: conversation.id }).then(
        (told) => (room = told),
        () => {},
      )
    }
    // The press that chooses it must still be fresh when the screen is asked for.
    if (add && screens) void screenPiece()
    if (pick && touch.current) {
      navigator.mediaDevices?.enumerateDevices().then(
        (devices) => (camera = devices.some((one) => one.kind === 'videoinput')),
        () => {},
      )
    }
  }
</script>

<span class="flex flex-none" bind:this={opener}>
  <IconButton icon="plus" label={t.attach} size={44} popovertarget={id} />
</span>

<Popover {id} style="--width: 300px" sheet bind:element={menu} onbeforetoggle={opening}>
  <ul class="flex flex-col gap-0.5">
    <MenuItem name={t.inside.use} icon="sparkle" after={more.chevronRight} onclick={() => choose(() => (choosing = 'use'))} />
    {#if pick}
      <MenuItem name={t.inside.photos} icon="image" onclick={() => choose(() => pick('image/*,video/*'))} />
      {#if camera}
        <MenuItem name={t.inside.camera} icon={more.camera} onclick={() => choose(() => pick('image/*', true))} />
      {/if}
      <MenuItem name={t.inside.files} icon="folder" onclick={() => choose(() => pick())} />
    {/if}
    <MenuItem name={t.inside.other} icon="messageCircle" after={more.chevronRight} onclick={() => choose(() => (choosing = 'conversation'))} />
    {#if add && screens}
      <MenuItem name={t.inside.piece} icon={more.monitor} onclick={() => choose(() => (cropping = true))} />
    {/if}
    {#if votable}
      <MenuItem name={t.vote.menu} icon="listChecks" onclick={() => choose(() => (voting = true))} />
    {/if}
    {#if notable}
      <MenuItem name={t.noting.menu} icon="mic" onclick={() => choose(note)} />
    {/if}
    {#if room}
      {const percent = $derived(percentOf(room.used, room.window))}
      <MenuItem name={t.inside.room} sub={t.inside.used(percent)} ruled after={more.chevronRight} onclick={() => choose(() => (looking = true))}>
        {#snippet lead()}<Ring {percent} size={narrow.current ? 20 : 18} />{/snippet}
      </MenuItem>
    {/if}
  </ul>
  {#if room?.summarizes && narrow.current}
    <p class="px-3.5 pt-1 text-13 text-muted">{t.inside.full(app.agent(room.agentId).name)}</p>
  {/if}
</Popover>

{#if choosing}
  {#await usePicker() then { default: UsePicker }}<UsePicker {conversation} others={choosing === 'conversation'} onclose={() => (choosing = undefined)} />{/await}
{/if}
{#if looking && room}
  {#await roomSheet() then { default: RoomSheet }}<RoomSheet {conversation} {room} onclose={() => (looking = false)} />{/await}
{/if}
{#if cropping && add}
  {#await screenPiece() then { default: ScreenPiece }}<ScreenPiece onclose={() => (cropping = false)} onuse={(file) => add([file])} />{/await}
{/if}
{#if voting}
  {#await voteDialog() then { default: VoteDialog }}<VoteDialog {conversation} onclose={() => (voting = false)} />{/await}
{/if}
{#if turningOn}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (turningOn = false)} />{/await}
{/if}
