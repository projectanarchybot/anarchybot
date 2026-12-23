<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { downloadJson } from '../lib/download'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Ask from '../ui/Ask.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import LockNote from '../ui/LockNote.svelte'

  type Props = { team: Agent[]; onclose: () => void }
  let { team, onclose }: Props = $props()

  /** As many as one file brings back. */
  const MOST = 20

  const app = useApp()
  const asking = new Asking()

  /** Whoever was taken out, so that all go at first. Past the most one file takes, the rest wait. */
  let left = $state.raw(untrack(() => team.slice(MOST).map((agent) => agent.id)))
  const going = $derived(team.map((agent) => agent.id).filter((id) => !left.includes(id)))

  const take = (id: string, on: boolean) => (left = on ? left.filter((other) => other !== id) : [...left, id])

  const download = () =>
    void asking.run(async () => {
      const file = await app.ask({ type: 'botFile', agentIds: going, skills: true, tasks: true })
      downloadJson(t.sharing.teamFile, 'bots', file.text)
      onclose()
    })
</script>

<Ask title={t.sharing.teamTitle} {onclose}>
  <div class="flex flex-col">
    {#each team as agent (agent.id)}
      <CheckRow
        name={agent.name}
        detail={agent.role}
        disabled={left.includes(agent.id) && going.length >= MOST}
        bind:checked={() => !left.includes(agent.id), (on) => take(agent.id, on)}
      >
        {#snippet start()}<Bot {agent} size={36} />{/snippet}
      </CheckRow>
    {/each}
  </div>
  <LockNote text={t.sharing.teamNever} />
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" class="h-10 px-4.5" aria-busy={asking.busy} onclick={going.length > 0 ? download : undefined}>{t.sharing.downloadBots(going.length)}</Button>
  {/snippet}
</Ask>
