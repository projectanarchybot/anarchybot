<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import OpenSafely from '../voice/OpenSafely.svelte'
  import Button from '../ui/Button.svelte'
  import Select from '../ui/Select.svelte'
  import { chooseMicrophone, chosenMicrophone, openMicrophone } from '../voice/mic'
  import { levelOf, type Level } from '../voice/sound'
  import Wave from '../voice/Wave.svelte'
  import ItemRow from './ItemRow.svelte'

  const BARS = 24
  const EVERY_MS = 100

  let chosen = $state(chosenMicrophone() ?? '')
  /** Empty until the browser may name them, which it does once one was opened. */
  let there = $state.raw<MediaDeviceInfo[]>([])
  let trying = $state(false)
  let levels = $state.raw<number[]>(Array<number>(BARS).fill(0))
  let problem = $state<string>()
  let heard: Level | undefined
  let clock: ReturnType<typeof setInterval> | undefined
  /** Counts what was asked for, so that a microphone that opens late is let go. */
  let asked = 0

  const gone = $derived(chosen !== '' && there.length > 0 && !there.some((one) => one.deviceId === chosen))

  async function list() {
    const all = (await navigator.mediaDevices?.enumerateDevices?.().catch(() => [])) ?? []
    // "default" and "communications" are other names of one of them, which the first choice is already.
    there = all.filter((one) => one.kind === 'audioinput' && !['', 'default', 'communications'].includes(one.deviceId))
  }

  function stop() {
    asked++
    clearInterval(clock)
    heard?.close()
    heard = undefined
    trying = false
    levels = levels.map(() => 0)
  }

  async function listen() {
    stop()
    const mine = ++asked
    trying = true
    problem = undefined
    try {
      const { stream } = await openMicrophone()
      const opened = levelOf(stream)
      if (mine !== asked) return opened.close()
      heard = opened
      clock = setInterval(() => (levels = [...levels.slice(1), opened.level()]), EVERY_MS)
      await list()
    } catch {
      if (mine !== asked) return
      stop()
      problem = window.isSecureContext ? t.voice.denied : t.voice.insecure
    }
  }

  function choose(id: string) {
    chosen = id
    chooseMicrophone(id || undefined)
    if (trying) void listen()
  }

  onMount(() => {
    void list()
    navigator.mediaDevices?.addEventListener?.('devicechange', list)
    return () => {
      navigator.mediaDevices?.removeEventListener?.('devicechange', list)
      stop()
    }
  })
</script>

<!-- The screen put away lets the microphone go. -->
<svelte:document onvisibilitychange={() => document.visibilityState === 'hidden' && stop()} />

<ItemRow title={t.voice.microphone} detail={gone ? t.voice.fellBack : trying ? t.voice.testing : ''} wrap wholeTitle>
  {#snippet end()}
    <Button class="h-11 px-4" aria-pressed={trying} onclick={() => (trying ? stop() : void listen())}>{trying ? t.voice.stopTest : t.voice.test}</Button>
  {/snippet}
  {#snippet below()}
    <div class="flex flex-col gap-2 pt-1">
      <Select class="w-full [&>select]:w-full" aria-label={t.voice.microphone} value={gone ? '' : chosen} onchoose={choose}>
        <option value="">{t.voice.microphoneDefault}</option>
        {#each there as one, at (one.deviceId)}
          <option value={one.deviceId}>{one.label || t.voice.microphoneNumbered(at + 1)}</option>
        {/each}
      </Select>
      {#if trying}<Wave {levels} height={26} class="w-full text-blue" />{/if}
      {#if problem}
        <Alert>{problem}</Alert>
        <OpenSafely />
      {/if}
    </div>
  {/snippet}
</ItemRow>
