<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  const recorder = later(() => import('./Recorder.svelte'))
  const voiceDialog = lazy(() => import('./VoiceDialog.svelte'))
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import type { Talking } from './talking'

  /** Shorter than this and the press was a tap: what is said goes to the field. */
  const TAP_MS = 400

  type Props = {
    ondictate: (text: string) => void
    /** `false` when nothing was understood. */
    onspeak: (recording: File) => Promise<boolean>
    /** Draws the field, with the microphone, and hides it while a recording takes its place. */
    children: Snippet<[Snippet, boolean]>
  }
  let { ondictate, onspeak, children }: Props = $props()

  const app = useApp()
  let talking = $state<Talking>()
  let asking = $state(false)
  let pressedAt = 0

  function press(event: PointerEvent) {
    if (app.voice !== 'on' || event.button !== 0) return
    pressedAt = event.timeStamp
    talking = 'hold'
  }

  function release(event: PointerEvent) {
    if (talking === 'hold') talking = event.type === 'pointercancel' || event.timeStamp - pressedAt < TAP_MS ? 'dictate' : 'send'
  }

  function click(event: MouseEvent) {
    if (app.voice === 'off') asking = true
    // From the keyboard there is no holding down.
    else if (event.detail === 0) talking = 'dictate'
  }
</script>

<svelte:window onpointerup={release} onpointercancel={release} />

{#snippet mic()}
  <IconButton icon="mic" label={t.talk} look="field" size={44} onpointerdown={press} onclick={click} />
{/snippet}

{@render children(mic, talking !== undefined)}
{#if talking}
  {#await recorder() then { default: Recorder }}
    <Recorder mode={talking} {ondictate} {onspeak} onsend={() => (talking = 'send')} onclose={() => (talking = undefined)} />
  {/await}
{/if}
{#if asking}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (asking = false)} />{/await}
{/if}
