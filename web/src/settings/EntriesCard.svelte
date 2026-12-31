<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { download } from '../lib/download'
  import { seenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Entry, EntryKind, Question } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** Who entered, from where, and what was refused. */

  const app = useApp()
  const asking = new Asking()

  /** The newest ones are on the screen; the file that is downloaded has them all. */
  const SHOWN = 6
  const LOOKS: Record<EntryKind, { icon: IconSource; color: 'blue' | 'yellow' | 'violet' | 'orange' }> = {
    entered: { icon: 'logIn', color: 'blue' },
    invited: { icon: 'logIn', color: 'blue' },
    wrongCode: { icon: more.triangleAlert, color: 'orange' },
    refused: { icon: more.triangleAlert, color: 'orange' },
    codeChanged: { icon: more.key, color: 'yellow' },
    role: { icon: 'users', color: 'violet' },
    leaving: { icon: 'users', color: 'violet' },
    staying: { icon: 'users', color: 'violet' },
    sentAway: { icon: 'users', color: 'violet' },
  }

  let entries = $state.raw<Entry[]>()
  /** The line said not to be who it claims, while that is confirmed. */
  let doubted = $state.raw<Entry>()

  const ask = (question: Extract<Question, { type: 'entries' | 'disownEntry' }>) => asking.run(async () => (entries = await app.ask(question)))

  onMount(() => void ask({ type: 'entries' }))

  function titleOf(entry: Entry): string {
    if (entry.kind === 'wrongCode') return t.record.wrongCode(entry.times)
    if (entry.kind === 'refused') return t.record.refused
    return t.record[entry.kind](app.otherPerson(entry.personId))
  }

  function detailOf(entry: Entry): string {
    // One who did it to themselves is named once, in the title.
    const by = entry.by !== undefined && entry.by !== entry.personId ? app.otherPerson(entry.by) : undefined
    return [seenAt(entry.at, now()), entry.device, entry.place && t.record.place[entry.place], by && t.record.by(by)].filter(Boolean).join(', ')
  }

  function save() {
    const quoted = (cell: string) => `"${cell.replaceAll('"', '""')}"`
    const rows = (entries ?? []).map((entry) => `${quoted(titleOf(entry))},${quoted(detailOf(entry))}`)
    download(t.record.file, new Blob([rows.join('\n')], { type: 'text/csv;charset=utf-8' }))
  }

  async function disown(entry: Entry) {
    if (await ask({ type: 'disownEntry', id: entry.id })) doubted = undefined
  }
</script>

<SettingsCard group="registro">
  {#snippet action()}
    {#if entries && entries.length > 0}<Button class="h-11 px-4" onclick={save}>{t.record.download}</Button>{/if}
  {/snippet}
  {#if asking.failure && !doubted}<Alert>{asking.failure}</Alert>{/if}
  {#if entries}
    <ul class="flex flex-col gap-2">
      {#each entries.slice(0, SHOWN) as entry (entry.id)}
        <ItemRow title={titleOf(entry)} detail={detailOf(entry)} wrap wholeTitle onopen={entry.open ? () => (doubted = entry) : undefined}>
          {#snippet start()}<Icon name={LOOKS[entry.kind].icon} color={LOOKS[entry.kind].color} size={32} />{/snippet}
        </ItemRow>
      {:else}
        <li class="text-13 text-muted">{t.record.none}</li>
      {/each}
    </ul>
    <p class="text-12 text-muted">{t.record.kept}</p>
  {/if}
</SettingsCard>

{#if doubted}
  {const entry = $derived(doubted!)}
  <Ask title={t.record.notMeTitle} onclose={() => (doubted = undefined)} accept={{ label: t.record.notMe, asking, run: () => void disown(entry) }}>
    <p class="font-medium">{titleOf(entry)}</p>
    <p class="text-13 text-muted">{detailOf(entry)}</p>
    <p class="text-muted">{t.record.notMeText}</p>
    {#if app.owns && entry.personId === app.person}<p class="text-muted">{t.record.notMeOwner}</p>{/if}
  </Ask>
{/if}
