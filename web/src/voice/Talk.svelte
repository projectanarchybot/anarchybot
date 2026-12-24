<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  const recorder = later(() => import('./Recorder.svelte'))
  const voiceDialog = lazy(() => import('./VoiceDialog.svelte'))
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { TALK } from '../lib/route'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import type { Talking } from './talking'

  /** Shorter than this and the press was a tap: what is said goes to the field. */
  const TAP_MS = 400

  type Props = {
    ondictate: (text: string) => void
    /** `false` when nothing was understood. Absent where only writing is wanted, as in a call. */
    onspeak?: (recording: File) => Promise<boolean>
    /**
     * A field that only takes words, such as that of a list: the microphone while it is empty, and
     * no button of its own.
     */
    only?: boolean
    /**
     * Draws the field and hides it while a recording takes its place. Its end is what is given
     * first, told whether nothing is written.
     */
    children: Snippet<[Snippet<[boolean]>, boolean]>
  }
  let { ondictate, onspeak, only = false, children }: Props = $props()

  const app = useApp()
  const voice = $derived((onspeak || only) && app.voice)
  let talking = $state<Talking>()
  let asking = $state(false)
  let pressedAt = 0
  /** A meeting being noted holds the microphone. */
  const taken = $derived(app.notetaking?.listening === true)

  // Asked by the shortcut of the installed program. The address goes back to home, so it is asked once.
  $effect(() => {
    if (location.hash !== TALK || !voice || only || taken) return
    history.replaceState(null, '', '#/')
    if (voice === 'on') talking = 'dictate'
    else asking = true
  })

  function press(event: PointerEvent) {
    if (app.voice !== 'on' || event.button !== 0) return
    pressedAt = event.timeStamp
    talking = 'hold'
  }

  function release(event: PointerEvent) {
    if (talking === 'hold') talking = !onspeak || event.type === 'pointercancel' || event.timeStamp - pressedAt < TAP_MS ? 'dictate' : 'send'
  }

  function click(event: MouseEvent) {
    if (app.voice === 'off') asking = true
    // From the keyboard there is no holding down.
    else if (event.detail === 0) talking = 'dictate'
  }
</script>

<svelte:window onpointerup={release} onpointercancel={release} />

{#snippet end(empty: boolean)}
  {#if voice && (!only || empty)}
    <IconButton icon="mic" label={t.talk} look={only ? 'muted' : 'field'} size={44} disabled={taken} onpointerdown={press} onclick={click} />
  {/if}
  <!-- On a phone, the microphone takes the place of the arrow while there is nothing to send. -->
  {#if !only && (!voice || !narrow.current || !empty)}
    <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" size={44} />
  {/if}
{/snippet}

{@render children(end, talking !== undefined)}
{#if talking}
  {#await recorder() then { default: Recorder }}
    <Recorder mode={talking} {ondictate} {onspeak} onsend={() => (talking = 'send')} onclose={() => (talking = undefined)} />
  {/await}
{/if}
{#if asking}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (asking = false)} />{/await}
{/if}
