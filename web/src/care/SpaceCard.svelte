<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { oneDecimal } from '../lib/format'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { LARGEST_FILE } from '../lib/protocol'
  import ItemRow from '../settings/ItemRow.svelte'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Meter from '../ui/Meter.svelte'
  import Select from '../ui/Select.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { useLooked } from './looked.svelte'

  const app = useApp()
  const looked = useLooked()
  const asking = new Asking()
  const space = $derived(looked.space)

  /** What the owner may let one file weigh. */
  const CHOICES = [100e6, 500e6, 2e9, 10e9, 50e9]

  onMount(() => void asking.run(() => looked.measure()))

  const parts = $derived(
    space && [
      { name: t.care.space.files, bytes: space.files, color: 'var(--blue)' },
      { name: t.care.space.backups, bytes: space.backups, color: 'var(--green)' },
      { name: t.care.space.voice, bytes: space.voice, color: 'var(--violet)' },
      { name: t.care.space.cleanable, bytes: space.cleanable, color: 'var(--orange)' },
    ],
  )
  // A bot that is gone has no name to say.
  const bots = $derived(
    (space?.bots ?? []).flatMap((bot) => {
      const found = app.workspace?.agents.find((agent) => agent.id === bot.agentId && !agent.removed)
      return found ? [{ ...bot, name: found.name }] : []
    }),
  )
  // Each bar is of what the program itself keeps, not of the whole disk.
  const kept = $derived((parts ?? []).reduce((sum, part) => sum + part.bytes, 0))
</script>

<SettingsCard group="espaco">
  {#snippet action()}
    {#if space}<span class="text-13 text-muted tabular-nums">{t.care.space.of(oneDecimal.format(space.used / 1e9), fileSize(space.total))}</span>{/if}
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !space}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else}
    <ul class="flex flex-col gap-3">
      {#each parts ?? [] as part (part.name)}
        <li class="flex flex-col gap-1.5">
          <p class="flex gap-2">
            <span class="flex-1">{part.name}</span>
            <span class="font-medium tabular-nums">{fileSize(part.bytes)}</span>
          </p>
          <Meter value={kept === 0 ? 0 : part.bytes / kept} bars={40} height={10} color={part.color} />
        </li>
      {/each}
    </ul>
    {#if bots.length > 0}
      <div class="flex flex-col gap-1.5">
        <h3 class="font-medium">{t.care.space.byBot}</h3>
        <ul class="flex flex-col gap-1.5">
          {#each bots as bot (bot.agentId)}
            <li class="flex gap-2">
              <span class="min-w-0 flex-1 truncate">{bot.name}</span>
              <span class="font-medium tabular-nums">{fileSize(bot.bytes)}</span>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
    {#if space.cleanable > 0}
      <Button
        class="h-11 w-full px-4"
        aria-busy={asking.busy}
        onclick={() => void asking.run(() => looked.free({ type: 'cleanSpace' }))}
      >
        {t.care.space.clean(fileSize(space.cleanable))}
      </Button>
    {/if}
    {#if space.extras.length > 0}
      <div class="flex flex-col gap-1.5">
        <h3 class="font-medium">{t.care.space.programs}</h3>
        <ul class="flex flex-col gap-1.5">
          {#each space.extras as extra (extra.key)}
            {const name = $derived(t.care.card.programs[extra.key] ?? extra.key)}
            <ItemRow title={name} detail={fileSize(extra.bytes)}>
              {#snippet end()}
                <Button class="h-11 px-4" aria-label={t.care.space.removeNamed(name)} onclick={() => void asking.inTurn(extra.key, () => looked.remove(extra.key))}>
                  {t.care.space.remove}
                </Button>
              {/snippet}
            </ItemRow>
          {/each}
        </ul>
      </div>
    {/if}
    <p class="text-13 text-muted">{t.care.space.note}</p>
    <label class="flex items-center gap-3">
      <span class="flex-1">{t.care.space.largest}</span>
      <Select
        look="chip"
        value={String(app.workspace?.largestFile ?? LARGEST_FILE)}
        onchoose={(chosen) => void asking.inTurn(chosen, () => app.ask({ type: 'setLargestFile', bytes: Number(chosen) }))}
      >
        {#each CHOICES as bytes (bytes)}<option value={String(bytes)}>{fileSize(bytes)}</option>{/each}
      </Select>
    </label>
  {/if}
</SettingsCard>
