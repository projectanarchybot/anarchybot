<script lang="ts">
  import { atWork, choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { foldersOf } from '../folders/folders'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Bot from '../ui/Bot.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import Ask from './Ask.svelte'
  import BotRow from './BotRow.svelte'
  import { UNTIL, untilAt, type Until } from './hours'
  import Tick from './Tick.svelte'

  type Props = { workspace: Workspace; onclose: () => void }
  let { workspace, onclose }: Props = $props()

  const ALL = 'all'
  const CHOSEN = 'chosen'

  const app = useApp()
  const bots = $derived(choosable(workspace.agents))
  /** The first folders with bots in their conversations: more would not fit in the choice. */
  const folders = $derived(
    foldersOf(workspace)
      .map((folder) => ({
        id: folder.id,
        name: folder.name,
        agentIds: [...new Set(workspace.conversations.filter((one) => one.folderId === folder.id).flatMap((one) => one.agentIds))],
      }))
      .filter((folder) => folder.agentIds.length > 0)
      .slice(0, 2),
  )
  let who = $state(ALL)
  let until = $state<Until>('tomorrow')
  let chosen = $state<Record<string, boolean>>({})
  let failure = $state<string>()

  const agentIds = $derived.by(() => {
    const ids = bots.map((one) => one.id)
    if (who === ALL) return ids
    if (who === CHOSEN) return ids.filter((id) => chosen[id])
    return ids.filter((id) => folders.find((folder) => folder.id === who)?.agentIds.includes(id))
  })
  const working = $derived(bots.filter((one) => agentIds.includes(one.id) && atWork(workspace, one.id)))
  const note = $derived([...working.map((one) => t.care.busy(one.name)), t.care.direct].join(' '))

  async function pause() {
    if (agentIds.length === 0) return
    try {
      await app.ask({ type: 'pause', agentIds, until: untilAt(until, now()) })
      onclose()
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<Ask title={t.care.pauseTitle} confirmLabel={t.care.pause} onconfirm={() => void pause()} {onclose} {failure}>
  <Segmented
    label={t.care.pauseTitle}
    fill
    options={[
      { value: ALL, label: t.care.everyone },
      ...folders.map((folder) => ({ value: folder.id, label: folder.name })),
      { value: CHOSEN, label: t.care.choose },
    ]}
    bind:value={who}
  />
  {#if who === CHOSEN}
    <div class="flex flex-col gap-2">
      {#each bots as bot (bot.id)}
        <BotRow as="label" title={bot.name} detail={bot.role}>
          {#snippet lead()}<Tick bind:checked={() => chosen[bot.id] ?? false, (value) => (chosen[bot.id] = value)} label={bot.name} />{/snippet}
          {#snippet end()}<Bot agent={bot} size={32} state="resting" still />{/snippet}
        </BotRow>
      {/each}
    </div>
  {/if}
  <Field label={t.care.until}>
    {#snippet children(field)}
      <Select {...field} value={until} onchoose={(value) => (until = value as Until)}>
        {#each UNTIL as one (one)}<option value={one}>{t.care.hours[one]}</option>{/each}
      </Select>
    {/snippet}
  </Field>
  <p class="text-13 leading-[19px] text-muted">{note}</p>
</Ask>
