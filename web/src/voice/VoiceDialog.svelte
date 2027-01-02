<script lang="ts">
  import { atTheMachine, computerSaid } from '../lib/computer'
  import { capitalized } from '../lib/page-format'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { tongueOf } from '../lib/tongue'
  import type { Question, VoiceStatus } from '../lib/protocol'
  import VoiceRows from '../settings/VoiceRows.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Meter from '../ui/Meter.svelte'
  import Modal from '../ui/Modal.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { more } from '../ui/moreIcons'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const id = $props.id()
  const face = { shape: 'petals', color: 'violet' } as const
  const looks = {
    hearing: { icon: 'mic', tone: 'blue', name: t.voice.hearing, by: t.voice.hearingBy },
    speaking: { icon: more.volume, tone: 'violet', name: t.voice.speaking, by: t.voice.speakingBy },
    live: { icon: more.phone, tone: 'green', name: t.voice.live, by: t.voice.liveBy },
    english: { icon: more.languages, tone: 'orange', name: t.voice.english, by: t.voice.englishBy },
  } as const

  const english = tongueOf(t.language) === 'en'

  let status = $state.raw<VoiceStatus>()
  /** The voice of English is only offered to who reads in it. */
  const parts = $derived(status?.parts.filter((part) => english || part.kind !== 'english') ?? [])
  /** What a call needs and the voice, on already, does not have. */
  const lacking = $derived(status?.state === 'on' ? status.parts.find((part) => part.kind === 'live' && !part.there) : undefined)
  /** A download asked from here, which the server may not be saying yet. */
  let started = $state(false)
  let failed = $state(false)

  async function ask(type: Extract<Question['type'], 'voice' | 'voiceInstall' | 'voiceCancel' | 'voiceRemove'>) {
    try {
      status = await app.ask(type === 'voiceInstall' ? { type, english } : { type })
      failed = false
    } catch {
      failed = true
    }
  }
  void ask('voice')

  // Asked again while there is a download to follow.
  $effect(() => {
    const now = status
    if (!now || (now.state === 'on' && !(started && lacking)) || now.state === 'unable') return
    if (now.state === 'off' && (!started || now.failed)) return
    const next = setTimeout(() => void ask('voice'), 1000)
    return () => clearTimeout(next)
  })
</script>

<Modal labelledby={id} {onclose} width={440} placement="search">
  <header class="flex h-15 flex-none items-center gap-2 px-3">
    <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={onclose} />
    <h2 class="text-16 font-semibold" {id}>{t.voice.title}</h2>
  </header>
  <div class="flex min-h-0 flex-1 flex-col gap-4.5 overflow-y-auto px-4 pt-4 pb-7">
    <div class="relative mx-auto size-[200px] flex-none" aria-hidden="true">
      <span class="absolute inset-0 text-violet scale-115 opacity-15"><Bot agent={face} size={200} bare /></span>
      <span class="absolute inset-0 text-violet scale-108 opacity-25"><Bot agent={face} size={200} bare /></span>
      <span class="relative"><Bot agent={face} size={200} state="listening" /></span>
    </div>
    <div class="flex flex-col gap-1.5 text-center">
      <p class="text-22 font-semibold">{t.voice.headline}</p>
      <p class="text-15 text-muted">{atTheMachine ? t.voice.runs(true) : t.voice.runsOn(computer.in)}</p>
    </div>
    {#if status}
      <section class="card flex-none gap-3.5! p-4!" aria-label={t.voice.downloads}>
        {#each parts as part (part.kind)}
          {const look = $derived(looks[part.kind])}
          <div class="flex items-center gap-3">
            <IconTile icon={look.icon} tone={look.tone} size={40} />
            <p class="min-w-0 flex-1">
              <span class="block font-semibold">{look.name}</span>
              <span class="block text-13 text-muted">{t.voice.size(part.bytes)}. {look.by}</span>
            </p>
          </div>
        {/each}
      </section>
    {/if}
    <!-- How this person has the voice, which only a voice that is on has. -->
    {#if status?.state === 'on'}<VoiceRows />{/if}
    <div class="mt-auto flex flex-col gap-2">
      {#if failed}<Alert>{t.voice.failed.broken}</Alert>{/if}
      {#if !status}
        {#if !failed}<span class="self-center"><Spinner label={t.settingsPage.loading} /></span>{/if}
      {:else if status.state === 'on'}
        <p class="text-center font-medium" role="status">{t.voice.on}</p>
        {#if lacking && app.owns}
          <p class="text-center text-muted">{t.voice.callNeeds(t.voice.size(lacking.bytes))}</p>
          <Button
            look="strong"
            class="h-13 text-15"
            onclick={() => {
              started = true
              void ask('voiceInstall')
            }}>{t.voice.download}</Button
          >
        {/if}
        {#if app.owns}<Button look="quiet" class="h-12" onclick={() => ask('voiceRemove')}>{t.voice.remove}</Button>{/if}
      {:else if status.state === 'unable'}
        <Alert>{atTheMachine || status.why === 'platform' ? t.voice.unable[status.why] : t.voice.weak[status.why](capitalized(computer.this))}</Alert>
      {:else if status.state === 'installing'}
        <div role="progressbar" aria-label={t.voice.downloads} aria-valuemin="0" aria-valuemax={status.total} aria-valuenow={status.done}>
          <Meter value={status.done / (status.total || 1)} />
        </div>
        <p class="text-center text-13 text-muted" role="status">{t.voice.getting(status.done, status.total)}</p>
        {#if app.owns}
          <Button
            look="quiet"
            class="h-12"
            onclick={() => {
              started = false
              void ask('voiceCancel')
            }}>{t.voice.cancel}</Button
          >
        {/if}
      {:else}
        {#if status.failed}<Alert>{t.voice.failed[status.failed]}</Alert>{/if}
        {#if app.owns}
          <Button
            look="strong"
            class="h-13 text-15"
            onclick={() => {
              started = true
              void ask('voiceInstall')
            }}>{t.voice.get}</Button
          >
          <Button look="quiet" class="h-12" onclick={onclose}>{t.voice.notNow}</Button>
        {:else}
          <p class="text-center text-muted">{t.voice.ownerOnly}</p>
        {/if}
      {/if}
    </div>
  </div>
</Modal>
