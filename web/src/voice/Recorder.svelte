<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Pill from '../ui/Pill.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { capture, type Capture } from './sound'
  import type { Talking } from './talking'
  import Wave from './Wave.svelte'

  const BARS = 24
  /** One file of this length is taken by the server, with room to spare. */
  const LONGEST_MS = 10 * 60_000
  const EVERY_MS = 100

  type Props = {
    mode: Talking
    ondictate: (text: string) => void
    /** Absent where only the words are wanted: then it is never sent as it is. */
    onspeak?: (recording: File) => Promise<boolean>
    onsend: () => void
    onclose: () => void
  }
  let { mode, ondictate, onspeak, onsend, onclose }: Props = $props()

  const app = useApp()
  let taken: Capture | undefined
  let clock: ReturnType<typeof setInterval> | undefined
  let listening = $state(false)
  let understanding = $state(false)
  let problem = $state<string>()
  let levels = $state.raw<number[]>(Array<number>(BARS).fill(0))
  let elapsed = $state(0)

  onMount(() => {
    let gone = false
    capture().then(
      (opened) => {
        if (gone) return opened.cancel()
        taken = opened
        listening = true
        // From here on it hears: a microphone may take long to open.
        const started = performance.now()
        clock = setInterval(() => {
          levels = [...levels.slice(1), opened.level()]
          elapsed = performance.now() - started
          if (elapsed >= LONGEST_MS) void finish()
        }, EVERY_MS)
      },
      () => (problem = window.isSecureContext ? t.voice.denied : t.voice.insecure),
    )
    return () => {
      gone = true
      clearInterval(clock)
      taken?.cancel()
    }
  })

  $effect(() => {
    if (mode === 'send' && listening) untrack(() => void finish())
  })

  async function finish() {
    const recorded = taken
    if (!recorded) return
    taken = undefined
    clearInterval(clock)
    understanding = true
    const asText = mode === 'dictate' || !onspeak
    try {
      const recording = await recorded.stop()
      if (!recording) return void (problem = t.voice.unheard)
      if (!asText) {
        if (!(await onspeak!(recording))) return void (problem = t.voice.unheard)
      } else {
        const text = (await app.dictate(recording)).trim()
        if (text === '') return void (problem = t.voice.unheard)
        ondictate(text)
      }
      onclose()
    } catch {
      problem = t.voice.failedToHear
    }
  }
</script>

<!-- Prevented, so that a dialog the recording is in stays open. -->
<svelte:window onkeydown={(event) => event.key === 'Escape' && !understanding && (event.preventDefault(), onclose())} />

<div class="flex flex-col gap-2.5" data-recording>
  {#if problem}
    <Alert class="flex items-center gap-3">
      <span class="min-w-0 flex-1">{problem}</span>
      <Button look="quiet" class="h-11 px-3 text-red-ink" onclick={onclose}>{t.voice.close}</Button>
    </Alert>
  {:else}
    <Pill lit>
      {#if understanding}
        <span class="flex flex-1 items-center justify-center gap-3 text-pill-muted" role="status">
          <Spinner size={18} />{t.voice.understanding}
        </span>
      {:else}
        <span class="flex rounded-full bg-pill-field text-white">
          <IconButton icon="trash" label={t.voice.discard} size={44} onclick={onclose} />
        </span>
        <Wave {levels} height={34} class="text-pill-blue" />
        <span class="flex-none text-18 font-medium text-pill-green tabular-nums">
          <span class="sr-only">{t.voice.recording}</span>
          {stopwatch(elapsed)}
        </span>
        <span class="flex rounded-full bg-white text-black">
          <IconButton
            icon={mode === 'dictate' ? 'check' : 'arrowUp'}
            label={mode === 'dictate' ? t.voice.write : t.voice.send}
            size={44}
            disabled={!listening}
            onclick={() => void finish()}
          />
        </span>
      {/if}
    </Pill>
    {#if !understanding}
      <p class="text-center text-13 text-muted">
        {mode === 'dictate' ? t.voice.pick : t.voice.release}
        {#if mode === 'dictate' && onspeak}
          <button type="button" class="min-h-11 px-2 font-medium text-blue-ink underline" onclick={onsend}>{t.voice.asAudio}</button>
        {/if}
      </p>
    {/if}
  {/if}
</div>
