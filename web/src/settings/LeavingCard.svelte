<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Leaving, OwnState, Question } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Select from '../ui/Select.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import BinDoor from '../bin/BinDoor.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /**
   * Conversations of this person that leave by themselves. Off until they turn it on. With `bin`,
   * who has no card of the backup finds the bin here.
   */
  let { wanted = false, bin = false }: { wanted?: boolean; bin?: boolean } = $props()

  const app = useApp()
  const asking = new Asking()

  let leaving = $state.raw<Leaving>()
  let listing = $state(false)

  /** What the server is asked of them, which always answers with how they stand. */
  const ask = (question: Extract<Question, { type: 'leaving' | 'leaveOld' | 'keepOld' }>) =>
    asking.run(async () => (leaving = await app.ask(question)))

  /** After how long the sound of what this person recorded goes. */
  let own = $state.raw<OwnState>()
  // Apart from the one above, for neither to hold the other.
  const recording = new Asking()
  const audio = (question: Extract<Question, { type: 'ownData' | 'setAudioDays' }>) => recording.inTurn(question, async () => (own = await app.ask(question)))

  /** What turning it on begins with. */
  const FIRST_DAYS = 90

  onMount(() => {
    void ask({ type: 'leaving' })
    void audio({ type: 'ownData' })
  })

  /** The day the next ones leave, and how many go on it: the others have their own day in the list. */
  const next = $derived.by(() => {
    const first = leaving?.conversations[0]
    if (!first) return
    const day = longDay(first.on)
    return { day, count: leaving!.conversations.filter((one) => longDay(one.on) === day).length }
  })
</script>

<SettingsCard group="antigas" {wanted}>
  {#if asking.failure || recording.failure}<Alert>{asking.failure ?? recording.failure}</Alert>{/if}
  {#if leaving}
    <ul>
      <!-- A year is what it begins with. -->
      <SwitchRow title={t.leaving.title} help={t.leaving.note} on={leaving.months !== undefined} set={(on) => void ask({ type: 'leaveOld', months: on ? 12 : undefined })} />
    </ul>
    {#if leaving.months !== undefined}
      <Field label={t.leaving.after}>
        {#snippet children(field)}
          <Select class="w-full" value={String(leaving!.months)} onchoose={(months) => void ask({ type: 'leaveOld', months: Number(months) })} {...field}>
            {#each Object.entries(t.leaving.months) as [months, name] (months)}
              <option value={months}>{name}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
      <div class="flex items-center gap-3 rounded-2xl bg-field px-4 py-3" role="status">
        <Icon name={more.archive} color="orange" size={32} />
        <div class="min-w-0 flex-1">
          <p class="font-medium">{next ? t.leaving.leaves(next.count, next.day) : t.leaving.none}</p>
          <p class="text-13 text-muted">{t.leaving.warned}</p>
        </div>
        {#if next}<Button class="h-11 px-4" onclick={() => (listing = true)}>{t.leaving.see}</Button>{/if}
      </div>
    {/if}
  {/if}
  {#if own}
    <ul>
      <SwitchRow title={t.leaving.audio} help={t.leaving.audioNote} on={own.audioDays !== undefined} set={(on) => void audio({ type: 'setAudioDays', days: on ? FIRST_DAYS : undefined })} />
    </ul>
    {#if own.audioDays !== undefined}
      <Field label={t.leaving.after}>
        {#snippet children(field)}
          <Select class="w-full" value={String(own!.audioDays)} onchoose={(days) => void audio({ type: 'setAudioDays', days: Number(days) })} {...field}>
            {#each Object.entries(t.leaving.audioDays) as [days, name] (days)}
              <option value={days}>{name}</option>
            {/each}
          </Select>
        {/snippet}
      </Field>
    {/if}
  {/if}
  {#if bin}
    <div class="-mx-3.5">
      <BinDoor />
    </div>
  {/if}
</SettingsCard>

{#if listing && leaving && leaving.conversations.length > 0}
  <TitledModal title={t.leaving.list} onclose={() => (listing = false)}>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <ul class="flex flex-col gap-3">
      {#each leaving.conversations as one (one.conversationId)}
        <ItemRow title={one.title} detail={t.leaving.on(longDay(one.on))}>
          {#snippet end()}
            <Button class="h-11 px-4" inert={asking.busy} aria-label="{t.leaving.keep}: {one.title}" onclick={() => void ask({ type: 'keepOld', conversationId: one.conversationId })}>
              {t.leaving.keep}
            </Button>
          {/snippet}
        </ItemRow>
      {/each}
    </ul>
  </TitledModal>
{/if}
