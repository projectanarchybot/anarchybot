<script lang="ts">
  import { capsOf } from '../keys/keymap'
  import { touch, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { DEFAULT_KEYS } from '../lib/way'
  import type { VoiceOwn } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import { voiceOwn } from '../voice/own.svelte'
  import Rule from './general/Rule.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import ItemRow from './ItemRow.svelte'
  import MicrophoneRow from './MicrophoneRow.svelte'

  /** How this person has the voice: what is of them alone, whoever turned it on. */
  const app = useApp()
  void voiceOwn.load(app, true)

  const own = $derived(voiceOwn.value)
  let failed = $state(false)

  function change(made: Partial<VoiceOwn>) {
    failed = false
    voiceOwn.change(app, made).catch(() => (failed = true))
  }

  const WAITS = ['short', 'normal', 'long'] as const
  const SPEEDS = ['80', '100', '125', '150']
  const times = (speed: string) => `${(Number(speed) / 100).toLocaleString(t.language)}×`
  /** As they come, the sentence written for them; changed, the keys themselves. */
  const chosen = $derived(app.order.way?.keys ?? {})
  const written = (combo: string) => capsOf(combo).join(' + ')
  const keys = $derived([
    [t.voice.keysDictate, chosen.dictate ? written(chosen.dictate) : t.voice.keysDictateSaid],
    [
      t.voice.keysNextBot,
      chosen.next || chosen.previous
        ? [written(chosen.next ?? DEFAULT_KEYS.next), written(chosen.previous ?? DEFAULT_KEYS.previous)].join(' · ')
        : t.voice.keysNextBotSaid,
    ],
  ])
</script>

{#if failed}<Alert>{t.voice.notKept}</Alert>{/if}
<ul class="flex flex-col gap-3">
  <MicrophoneRow />
  {#if own}
    <Rule />
    <ItemRow title={t.voice.wait} detail={t.voice.waitHelp} wrap wholeTitle>
      {#snippet below()}
        <Segmented
          label={t.voice.wait}
          fill
          options={WAITS.map((value) => ({ value, label: t.voice.waits[value] }))}
          bind:value={() => own.wait, (wait) => change({ wait })}
        />
      {/snippet}
    </ItemRow>
    <Rule />
    <ItemRow title={t.voice.speed} detail={t.voice.speedHelp} wrap wholeTitle>
      {#snippet below()}
        <Segmented
          label={t.voice.speed}
          fill
          options={SPEEDS.map((value) => ({ value, label: times(value) }))}
          bind:value={() => String(own.speed), (speed) => change({ speed: Number(speed) })}
        />
      {/snippet}
    </ItemRow>
    <Rule />
    <SwitchRow title={t.voice.reads} help={t.voice.readsHelp} on={own.reads} set={(reads) => change({ reads })} />
  {/if}
  <!-- A phone has no such keys. -->
  {#if !touch.current}
    {#each keys as [title, said] (title)}
      <Rule />
      <ItemRow title={title!} detail={said!} wrap wholeTitle>
      </ItemRow>
    {/each}
  {/if}
</ul>
