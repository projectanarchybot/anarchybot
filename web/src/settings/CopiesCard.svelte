<script lang="ts">
  import { onMount } from 'svelte'
  import ProofDialog from '../anywhere/ProofDialog.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { dayOf, fileSize } from '../lib/page-format'
  import type { Copies, CopyKind, Places } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import Select from '../ui/Select.svelte'
  import Window from '../ui/Window.svelte'
  import CopyPlaceDialog from './CopyPlaceDialog.svelte'
  import CopyServerDialog from './CopyServerDialog.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** How often it is asked again while the first copy is on its way. */
  const AGAIN = 5_000

  const app = useApp()
  const asking = new Asking()

  let copies = $state.raw<Copies>()
  /** The kind of place being set up, while its window is open. */
  let setting = $state<CopyKind>()
  /** The key of the copies, while who asked for it looks at it. */
  let shown = $state<string>()
  let places = $state.raw<Places>()
  /** Turning on getting in by e-mail waits for a yes of the person. */
  let proving = $state(false)
  /** What is kept here cannot be asked for by another server while getting in by e-mail is off. */
  const closed = $derived(copies?.takes === true && places?.account?.sure === false)

  const ask = (question: { type: 'copies' } | { type: 'stopCopies' } | { type: 'stopTakingCopies' }) =>
    asking.run(async () => (copies = await app.ask(question)))

  onMount(
    () =>
      void asking.run(async () => {
        copies = await app.ask({ type: 'copies' })
        places = await app.ask({ type: 'places' })
      }),
  )

  function takeAskings() {
    if (places?.needsCode) proving = true
    else void asking.run(async () => (places = await app.ask({ type: 'setAccountSure', on: true })))
  }

  $effect(() => {
    if (!copies?.sends || copies.sentAt !== undefined || copies.failed) return
    const again = setTimeout(() => void ask({ type: 'copies' }), AGAIN)
    return () => clearTimeout(again)
  })

  const show = (kept: boolean) => asking.run(async () => (shown = (await app.ask({ type: 'showCopiesKey', kept })).key))
  const set = (told: Copies) => ((copies = told), (setting = undefined))
  /** The place outside, for who chose to see what the program sets up by itself. */
  const bucketToo = $derived(app.advanced || copies?.kind === 'bucket')
</script>

{#snippet quiet(label: string, onclick: () => void)}
  <Button look="quiet" class="h-9 px-2.5 max-mid:h-11" {onclick}>{label}</Button>
{/snippet}

<SettingsCard group="fora">
  <p class="text-13 text-muted">{t.elsewhere.about}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if copies}
    <!-- On while its window is open, so that closing it turns the switch back off. -->
    <ul>
      <SwitchRow
        title={t.elsewhere.also}
        help={t.elsewhere.locked}
        on={copies.sends || setting !== undefined}
        set={(on) => (on ? (setting = copies?.kind) : void ask({ type: 'stopCopies' }))}
      />
    </ul>
    {#if copies.sends}
      <Field label={t.elsewhere.where}>
        {#snippet children(field)}
          <Select class="w-full" value={copies!.kind} onchoose={(kind) => (setting = kind as CopyKind)} {...field}>
            <option value="server">{t.elsewhere.server}</option>
            {#if bucketToo}<option value="bucket">{t.elsewhere.bucket}</option>{/if}
          </Select>
        {/snippet}
      </Field>
      <div class="flex items-center gap-3 rounded-2xl bg-field px-4 py-3" role="status">
        <Icon name={copies.failed ? 'x' : 'check'} class={copies.failed ? 'text-red-ink' : 'text-green'} />
        <div class="min-w-0 flex-1">
          {#if copies.failed}
            <p class="font-medium text-red-ink">{t.elsewhere.failed}</p>
            <p class="text-13 text-muted">{t.elsewhere.triesAgain}</p>
          {:else if copies.sentAt === undefined}
            <p class="font-medium">{t.elsewhere.sending}</p>
            <p class="text-13 text-muted">{t.elsewhere.keeps}</p>
          {:else}
            <p class="font-medium">{t.elsewhere.last(dayOf(copies.sentAt, now()), timeOfDay(copies.sentAt))}</p>
            <p class="text-13 text-muted">{t.elsewhere.size(fileSize(copies.sentBytes ?? 0))}</p>
          {/if}
        </div>
      </div>
    {/if}
    {#if copies.sends && copies.server}
      <div class="flex flex-wrap items-center gap-2 text-13">
        <p class="min-w-0 flex-1 text-muted">{t.elsewhere.goesTo(copies.server)}</p>
        {@render quiet(t.servers.other, () => (setting = 'server'))}
        {@render quiet(t.elsewhere.showKey, () => void show(false))}
      </div>
    {/if}
    {#if copies.takes}
      <div class="flex flex-wrap items-center gap-2 text-13">
        <p class="min-w-0 flex-1 text-muted">{copies.keeps ? t.elsewhere.keepsOf(copies.keeps) : t.elsewhere.taking}</p>
        {#if copies.keeps}{@render quiet(t.elsewhere.showKey, () => void show(true))}{/if}
        {@render quiet(t.elsewhere.stopTaking, () => void ask({ type: 'stopTakingCopies' }))}
      </div>
    {/if}
    {#if closed}
      <div class="flex flex-wrap items-center gap-2 text-13">
        <p class="min-w-0 flex-1 text-muted">{t.restore.emailOff}</p>
        {@render quiet(t.restore.emailOn, takeAskings)}
      </div>
    {/if}
  {/if}
</SettingsCard>

{#if setting === 'server'}
  <CopyServerDialog onclose={() => (setting = undefined)} onset={set} onbucket={bucketToo ? () => (setting = 'bucket') : undefined} />
{:else if setting && copies}
  <CopyPlaceDialog {copies} onclose={() => (setting = undefined)} onset={set} />
{/if}

{#if proving}
  <ProofDialog title={t.restore.emailOn} command={{ type: 'setAccountSure', on: true }} onclose={() => (proving = false)} />
{/if}

{#if shown !== undefined}
  <Window title={t.elsewhere.lockKey} onclose={() => (shown = undefined)}>
    <p>{t.elsewhere.keptBoth}</p>
    <Command command={shown} label={t.care.apps.copyKey} />
    {#snippet actions()}
      <Button look="strong" onclick={() => (shown = undefined)}>{t.close}</Button>
    {/snippet}
  </Window>
{/if}
