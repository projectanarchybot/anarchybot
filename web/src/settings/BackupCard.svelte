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
  import Command from '../ui/Command.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import { more } from '../ui/moreIcons'
  import MoveOutDialog from './MoveOutDialog.svelte'
  import SwitchRow from './general/SwitchRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { backup: Backup; wanted: boolean }
  let { backup, wanted }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  const days = $derived(daysWithCopy(backup.days, now()))
  const run = $derived(streak(days))

  let restoring = $state(false)
  let movingOut = $state(false)
  let goingBack = $state(false)
  let toCopy = $state(false)
  let downloading = $state(false)
</script>

<SettingsCard group="backup" {wanted}>
  {#if backup.at !== undefined}
    <p class="flex items-baseline gap-2">
      <span class="text-28 font-semibold first-letter:uppercase">{dayOf(backup.at, now())}</span>
      <span class="text-13 text-muted tabular-nums">{timeOfDay(backup.at)}, {fileSize(backup.bytes ?? 0)}</span>
    </p>
  {/if}
  <div class="flex h-5.5 gap-[3px]" aria-hidden="true">
    {#each days as had, index (index)}
      <span class={['flex-1 rounded-[3px]', had ? 'bg-green' : 'bg-line']}></span>
    {/each}
  </div>
  <p class={['text-13', backup.failed ? 'text-red-ink' : 'text-muted']} role="status">
    {backup.failed ? t.backup.failed : backup.at === undefined ? t.backup.none : t.backup.inARow(run)}
  </p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul>
    <SwitchRow
      title={t.preparing.care.copy.name}
      help={t.preparing.care.copy.help(computer.in)}
      on={backup.daily}
      set={(on) => void asking.inTurn(on, () => app.change({ type: 'setDailyBackup', on }))}
    />
  </ul>
  <div class="flex flex-wrap gap-1">
    <Button class="h-10 px-3.5 max-mid:h-11" aria-busy={asking.busy} onclick={() => void asking.run(() => app.change({ type: 'backUp' }))}>
      {t.backup.now}
    </Button>
    <Button look="quiet" class="h-10 px-2.5 max-mid:h-11" aria-expanded={restoring} onclick={() => (restoring = !restoring)}>
      {t.backup.restore}
    </Button>
    <Button look="quiet" class="h-10 px-2.5 max-mid:h-11" onclick={() => (goingBack = true)}>{t.care.moments.button}</Button>
  </div>
  <div class="flex flex-wrap gap-1">
    <Button look="quiet" class="h-10 px-2.5 max-mid:h-11" onclick={() => (movingOut = true)}>{t.move.button}</Button>
    <Button look="quiet" class="h-10 px-2.5 max-mid:h-11" onclick={() => (downloading = true)}>{t.download.title}</Button>
  </div>
  {#if downloading}<DownloadWindow onclose={() => (downloading = false)} />{/if}
  {#if movingOut}<MoveOutDialog onclose={() => (movingOut = false)} />{/if}
  {#if goingBack}<MomentWindow onclose={() => (goingBack = false)} />{/if}
  {#if restoring}
    <div class="flex flex-col gap-2 text-13">
      <p>{t.backup.how(computer.in)}</p>
      <Command command="anarchy-bot restore <{t.backup.file}>" />
      <p class="text-muted [overflow-wrap:anywhere]">{t.backup.keptIn(backup.folder)}</p>
      <ul class="flex max-h-40 flex-col gap-1 overflow-y-auto">
        {#each backup.copies as copy (copy.name)}
          <li class="flex gap-2">
            <code class="min-w-0 flex-1 font-mono [overflow-wrap:anywhere]">{copy.name}</code>
            <span class="text-muted">{dayOf(copy.at, now())}</span>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
  <div class="-mx-3.5">
    <LinkRow icon={more.history} tone="blue" title={t.copies.door} note={t.copies.doorNote} onclick={() => (toCopy = true)} />
    <BinDoor />
  </div>
  {#if toCopy}<CopyWindow copies={backup.copies} onclose={() => (toCopy = false)} />{/if}
</SettingsCard>
