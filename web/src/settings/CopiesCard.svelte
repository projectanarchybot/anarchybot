<script lang="ts">
  import { onMount } from 'svelte'
  import KeyShown from '../care/KeyShown.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { dayOf, fileSize } from '../lib/page-format'
  import type { Copies, CopyKind } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import Select from '../ui/Select.svelte'
  import CopyPlaceDialog from './CopyPlaceDialog.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** How often it is asked again while the first copy is on its way. */
  const AGAIN = 5_000

  const app = useApp()
  const asking = new Asking()

  let copies = $state.raw<Copies>()
  /** The kind of place being set up, while its window is open. */
  let setting = $state<CopyKind>()
  /** Shown once, and gone with the window. */
  let made = $state.raw<{ key: string; address: string }>()

  const ask = (question: { type: 'copies' } | { type: 'stopCopies' }) =>
    asking.run(async () => (copies = await app.ask(question)))

  onMount(() => void ask({ type: 'copies' }))

  $effect(() => {
    if (!copies?.sends || copies.sentAt !== undefined || copies.failed) return
    const again = setTimeout(() => void ask({ type: 'copies' }), AGAIN)
    return () => clearTimeout(again)
  })

  function receive() {
    void asking.run(async () => (made = (await app.ask({ type: 'acceptCopies', on: true })) as { key: string; address: string }))
  }

  function received() {
    made = undefined
    void ask({ type: 'copies' })
  }
</script>

<SettingsCard group="fora">
  <p class="text-13 text-muted">{t.elsewhere.about}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if copies}
    <ul>
      <SwitchRow
        title={t.elsewhere.also}
        help={t.elsewhere.locked}
        on={copies.sends}
        set={(on) => (on ? (setting = copies?.kind) : void ask({ type: 'stopCopies' }))}
      />
    </ul>
    {#if copies.sends}
      <Field label={t.elsewhere.where}>
        {#snippet children(field)}
          <Select class="w-full" value={copies!.kind} onchoose={(kind) => (setting = kind as CopyKind)} {...field}>
            <option value="server">{t.elsewhere.server}</option>
            <option value="bucket">{t.elsewhere.bucket}</option>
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
        <Button look="quiet" class="h-9 px-2.5 max-mid:h-11" onclick={() => (setting = copies?.kind)}>{t.tight.change}</Button>
      </div>
    {/if}
    {#if copies.takes}
      <div class="flex items-center gap-2 text-13">
        <p class="min-w-0 flex-1 text-muted">{t.elsewhere.taking}</p>
        <Button look="quiet" class="h-9 px-2.5 max-mid:h-11" onclick={() => void asking.run(async () => (copies = (await app.ask({ type: 'acceptCopies', on: false })) as Copies))}>
          {t.elsewhere.stopTaking}
        </Button>
      </div>
    {:else}
      <Button look="quiet" class="h-10 self-start px-2.5 max-mid:h-11" onclick={receive}>{t.elsewhere.take}</Button>
    {/if}
  {/if}
</SettingsCard>

{#if setting && copies}
  <CopyPlaceDialog kind={setting} {copies} onclose={() => (setting = undefined)} onset={(set) => ((copies = set), (setting = undefined))} />
{/if}

{#if made}
  <KeyShown title={t.elsewhere.take} how={t.elsewhere.takeHow} keyName={t.elsewhere.serverKey} addressName={t.elsewhere.address} {...made} onclose={received} />
{/if}
