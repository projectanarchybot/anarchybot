<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { daysBetween } from '../lib/format'
  import { dateOf, dayAndTime, dayOf, fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Ahead, Backup, CopyShut, Moments } from '../lib/protocol'
  import PeekInput from '../sites/PeekInput.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import FileField from '../ui/FileField.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import BotRow from './BotRow.svelte'
  import ChoiceRow from './ChoiceRow.svelte'
  import DayHourFields, { clockOf, momentRefused, momentSaid } from './DayHourFields.svelte'
  import WhileGoing from './WhileGoing.svelte'

  type Props = { copies: Backup['copies']; onclose: () => void }
  let { copies, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const group = $props.id()
  const PICKED = 'has-checked:inset-ring-2 has-checked:inset-ring-blue'

  let moments = $state.raw<Moments>()
  /** A moment to go back to, or where one is still to be said. */
  let picked = $state<number | 'moment' | 'file'>()
  let step = $state<'choose' | 'moment' | 'file'>('choose')
  /** What going back would leave out, asked before doing it. */
  let ahead = $state.raw<Ahead>()
  let going = $state(false)
  let day = $state(dateOf(Date.now()))
  let hour = $state(clockOf(Date.now()))
  let wrong = $state<string>()
  let file = $state<File>()
  /** The file is at the server already, which one mistyped password does not send again. */
  let sent = $state(false)
  let password = $state('')
  let shut = $state<CopyShut>()
  let unsent = $state(false)
  let missing = $state(false)
  let chooser = $state<FileField>()

  const point = $derived(moments?.points[0])
  const locked = $derived(file?.name.endsWith('.anbcopy') || shut === 'needsPassword' || shut === 'wrongPassword')

  onMount(() => void asking.run(async () => (moments = await app.ask({ type: 'moments' }))))

  function look(at: number) {
    void asking.run(async () => (ahead = await app.ask({ type: 'ahead', at })))
  }

  function chosen(brought: File) {
    file = brought
    missing = false
    sent = false
    shut = undefined
    unsent = false
  }

  async function open(brought: File) {
    unsent = false
    shut = undefined
    if (!sent) {
      const reply = await fetch('/own-copy', { method: 'POST', body: brought }).catch(() => undefined)
      sent = reply?.ok === true
      unsent = !sent
    }
    if (!sent) return
    const answer = await app.ask({ type: 'openCopy', ...(password !== '' && { password }) })
    if ('why' in answer) shut = answer.why
    else ahead = answer
  }

  async function back(at: number) {
    // What was opened from a file is not among what is kept here.
    await app.ask(step === 'file' ? { type: 'goBackOpened' } : { type: 'goBack', at })
    going = true
  }

  function submit() {
    if (ahead) {
      const { at } = ahead
      void asking.run(() => back(at))
    } else if (step === 'moment') {
      const at = new Date(`${day}T${hour}`).getTime()
      wrong = momentRefused(at, moments)
      if (wrong === undefined) look(at)
    } else if (step === 'file') {
      const brought = file
      missing = !brought
      if (brought) void asking.run(() => open(brought))
      else chooser?.focus()
    } else if (typeof picked === 'number') look(picked)
    else if (picked !== undefined) step = picked
  }

  function again() {
    step = 'choose'
    sent = false
  }
</script>

<Dialog
  title={ahead ? t.copies.sure(dayAndTime(ahead.at, now())) : t.copies.door}
  width={420}
  submitLabel={going ? undefined : ahead ? t.care.moments.go : t.copies.next}
  cancelLabel={going ? t.close : t.cancel}
  busy={asking.busy}
  onback={!ahead && step !== 'choose' ? again : undefined}
  {onclose}
  onsubmit={submit}
>
  <div class="flex flex-col gap-2">
    <WhileGoing failure={asking.failure} {going}>
      {#if ahead}
        <p>
          {ahead.first === null ? t.copies.nothing : t.copies.leaves(ahead.messages, ahead.files, daysBetween(ahead.first, now()) === 0)}
        </p>
        <BotRow title={t.copies.stops} detail={t.copies.using(ahead.people)} wrap>
          {#snippet lead()}<IconTile icon={more.triangleAlert} tone="orange" />{/snippet}
        </BotRow>
      {:else if step === 'moment'}
        <DayHourFields bind:day bind:hour oninput={() => (wrong = undefined)} />
        {#if wrong}<p class="text-13 text-red-ink" role="alert">{wrong}</p>{/if}
      {:else if step === 'file'}
        <FileField
          label={t.copies.pick}
          accept=".anbcopy,.gz"
          {file}
          error={missing ? t.copies.noFile : undefined}
          onpicked={chosen}
          bind:this={chooser}
        />
        {#if locked}
          <Field label={t.copies.password}>
            {#snippet children(field)}<PeekInput {field} bind:value={password} />{/snippet}
          </Field>
        {/if}
        {#if shut}<Alert>{t.copies.shut[shut]}</Alert>{/if}
        {#if unsent}<Alert>{t.copies.notSent}</Alert>{/if}
      {:else}
        {#if moments?.went?.failed}<Alert>{t.care.moments.failed}</Alert>{/if}
        <div class="flex flex-col gap-2" role="radiogroup" aria-label={t.copies.door}>
          {#if point}
            <ChoiceRow name={group} value={point.at} bind:picked title={momentSaid(point.at)} detail={t.care.moments.before(point.name)} class={PICKED} />
          {/if}
          <ChoiceRow name={group} value="moment" bind:picked title={t.copies.moment} detail={t.copies.momentNote} class={PICKED} />
          {#each copies as copy (copy.name)}
            <ChoiceRow
              name={group}
              value={copy.at}
              bind:picked
              title={copy.before ? t.copies.before : t.copies.copy(dayOf(copy.at, now()).toLowerCase())}
              detail={t.copies.checked(fileSize(copy.bytes))}
              class={PICKED}
            />
          {/each}
          <ChoiceRow name={group} value="file" bind:picked title={t.copies.file} detail={t.copies.fileNote} class={PICKED} />
        </div>
      {/if}
    </WhileGoing>
  </div>
</Dialog>
