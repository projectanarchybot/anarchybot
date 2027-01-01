<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { startOfDay, timeOfDay } from '../lib/format'
  import { capitalized, dayAndTime, dayOf, fileSize, seenAt, workTime } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AgentColor, Mark } from '../lib/protocol'
  import ItemRow from '../settings/ItemRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  let marks = $state.raw<Mark[]>()
  const words = $derived(t.care.happened)

  const read = () => asking.run(async () => (marks = (await app.ask({ type: 'happened' })).marks))
  onMount(() => void read())

  type Told = { icon: IconSource; color: AgentColor; title: string; detail: string }

  /** One thing that happened, in plain words. */
  function told(mark: Mark): Told {
    const when = seenAt(mark.at, now())
    // Each detail starts its line, also with a day that is written small inside a sentence.
    const said = (icon: IconSource, color: AgentColor, title: string, detail = when): Told => ({ icon, color, title, detail: capitalized(detail) })
    switch (mark.what) {
      case 'out': {
        const oneDay = startOfDay(mark.from) === startOfDay(mark.at)
        const between = oneDay
          ? words.sameDay(dayOf(mark.from, now()), timeOfDay(mark.from), timeOfDay(mark.at))
          : t.care.checkup.server.fromTo(dayAndTime(mark.from, now()), dayAndTime(mark.at, now()))
        return said(mark.why === 'power' ? 'plug' : more.server, 'orange', words.out[mark.why], between)
      }
      case 'version': {
        const title = mark.newer ? words.updated(mark.version) : words.downgraded(mark.version)
        return said(more.refresh, 'blue', title, words.outFor(when, workTime(mark.at - mark.from)))
      }
      case 'wentBack':
        return said(more.refresh, 'blue', words.wentBack, words.wentBackTo(when, dayAndTime(mark.to, now())))
      case 'notWentBack':
        return said(more.refresh, 'orange', words.notWentBack)
      case 'copied':
        return said(more.archive, 'green', words.copied, words.sized(when, fileSize(mark.bytes)))
      case 'notCopied':
        return said(more.archive, 'orange', words.notCopied)
      case 'repaired':
        return said(more.wrench, 'violet', words.repaired(t.care.fixing.parts[mark.part]))
      case 'diskShort':
        return said(more.triangleAlert, 'orange', words.diskShort)
      case 'freed':
        return said(more.server, 'blue', words.freed(fileSize(mark.bytes)))
      case 'toolUpdated':
        return said(more.refresh, 'blue', words.toolUpdated(mark.tool === 'codex' ? 'Codex' : 'Claude Code', mark.version))
      case 'serverConfirmed':
        return said('shield', 'blue', words.serverConfirmed(mark.server))
      case 'copyHandedOver':
        return said('shield', 'blue', words.copyHandedOver(mark.server))
    }
  }
</script>

<Window title={words.title} {onclose}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !marks}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if marks.length === 0}
    <p class="text-muted">{words.none}</p>
  {:else}
    <ul class="flex flex-col gap-4">
      <!-- Read once, and never reordered. -->
      {#each marks as mark}
        {const one = $derived(told(mark))}
        <ItemRow strong wholeTitle wrap title={one.title} detail={one.detail}>
          {#snippet start()}<Icon name={one.icon} color={one.color} size={36} />{/snippet}
        </ItemRow>
      {/each}
    </ul>
  {/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
    {#if asking.failure}<Button aria-busy={asking.busy} onclick={() => void read()}>{t.care.fixing.again}</Button>{/if}
  {/snippet}
</Window>
