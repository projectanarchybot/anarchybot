<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import BinDoor from '../bin/BinDoor.svelte'
  import CopyWindow from '../care/CopyWindow.svelte'
  import DownloadWindow from '../care/DownloadWindow.svelte'
  import MomentWindow from '../care/MomentWindow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { daysWithCopy, streak } from '../lib/backups'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { dayOf, fileSize } from '../lib/page-format'
  import type { Backup } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Tag from '../ui/Tag.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import { more } from '../ui/moreIcons'
  import MoveOutDialog from './MoveOutDialog.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import CardRow from './CardRow.svelte'
  import CopiesCard from './CopiesCard.svelte'
  import { marked } from './finding.svelte'
  import { shows } from './groups'

  type Props = { backup: Backup; wanted: boolean }
  let { backup, wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const days = $derived(daysWithCopy(backup.days, now()))
  const run = $derived(streak(days))

  const id = $props.id()
  let ways = $state(false)
  let movingOut = $state(false)
  let goingBack = $state(false)
  let toCopy = $state(false)
  let downloading = $state(false)
</script>

<section class="surface flex flex-none flex-col gap-2.5 rounded-3xl p-4.5" aria-labelledby={id} tabindex="-1" {@attach shows(wanted)} {@attach marked('backup')}>
  <div class="flex items-center gap-3">
    <h2 class="min-w-0 flex-1 text-16 font-semibold" {id}>{t.settingsPage.groups.backup}</h2>
    {#if days.at(-1) && !backup.failed}
      <Tag tone="green"><span class="size-1.5 rounded-full bg-green" aria-hidden="true"></span>{t.general.upToDate}</Tag>
    {/if}
  </div>
  {#if backup.at !== undefined}
    <p class="flex items-baseline gap-2">
      <span class="text-24 font-semibold first-letter:uppercase">{dayOf(backup.at, now())}</span>
      <span class="text-13 text-muted tabular-nums">{timeOfDay(backup.at)}, {fileSize(backup.bytes ?? 0)}</span>
    </p>
  {/if}
  <div class="flex h-5.5 gap-[3px]" aria-hidden="true">
    {#each days as had, index (index)}
      <span class={['flex-1 rounded-[3px]', had ? 'bg-green' : 'bg-line']}></span>
    {/each}
  </div>
  {#if backup.failed || backup.at === undefined}
    <p class={['text-13', backup.failed ? 'text-red-ink' : 'text-muted']} role="status">{backup.failed ? t.backup.failed : t.backup.none}</p>
  {/if}
  {#if asking.failure && !ways}<Alert>{asking.failure}</Alert>{/if}
  <div class="flex flex-wrap gap-1.5">
    <Button class="h-11 px-4" aria-busy={asking.busy} onclick={() => void asking.run(() => app.change({ type: 'backUp' }))}>{t.backup.now}</Button>
    <Button look="quiet" class="h-11 px-2.5" onclick={() => (ways = true)}>{t.backup.restore}</Button>
  </div>
  {#if app.owns}
    <ul class="border-t border-line">
      <CardRow names={['fora']} title={t.settingsPage.groups.fora} detail={t.settingsPage.server.outside}>
        {#snippet card()}<CopiesCard />{/snippet}
      </CardRow>
    </ul>
  {/if}
</section>

<!-- The ways to have the copies back, one touch behind "Restaurar". -->
{#if ways}
  <TitledModal title={t.backup.ways} onclose={() => (ways = false)}>
    <ul>
      <SwitchRow
        title={t.preparing.care.copy.name}
        help={t.preparing.care.copy.help(computer.in)}
        on={backup.daily}
        set={(on) => void asking.inTurn(on, () => app.change({ type: 'setDailyBackup', on }))}
      />
    </ul>
    <p class="text-13 text-muted">{t.backup.inARow(run)}</p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <div class="-mx-3.5">
      <LinkRow icon={more.history} tone="blue" title={t.copies.door} note={t.copies.doorNote} onclick={() => (toCopy = true)} />
      <BinDoor />
    </div>
    <div class="flex flex-col items-start gap-1">
      <Button look="quiet" class="h-11 px-2.5" onclick={() => (goingBack = true)}>{t.care.moments.button}</Button>
      <Button look="quiet" class="h-11 px-2.5" onclick={() => (downloading = true)}>{t.download.title}</Button>
      <Button look="quiet" class="h-11 px-2.5" onclick={() => (movingOut = true)}>{t.move.button}</Button>
    </div>
  </TitledModal>
{/if}
{#if downloading}<DownloadWindow onclose={() => (downloading = false)} />{/if}
{#if movingOut}<MoveOutDialog onclose={() => (movingOut = false)} />{/if}
{#if goingBack}<MomentWindow onclose={() => (goingBack = false)} />{/if}
{#if toCopy}<CopyWindow copies={backup.copies} onclose={() => (toCopy = false)} />{/if}
