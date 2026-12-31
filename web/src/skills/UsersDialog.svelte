<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { choosable } from '../lib/agents'
  import { t } from '../lib/page-texts'
  import type { SkillUsers, Workspace } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import IconTile from '../ui/IconTile.svelte'

  /** Which bots use a skill, chosen all at once, with how much each one used it. */
  /** `using` are the bots that use it as the dialog opens. */
  type Props = { workspace: Workspace; id: string; name: string; using: string[]; onclose: () => void }
  let { workspace, id, name, using, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const bots = $derived(choosable(workspace.agents))
  const chosen = new SvelteSet<string>()
  let told = $state.raw<SkillUsers>()
  let everyone = $state(false)

  void asking.run(async () => {
    told = await app.ask({ type: 'skillUsers', id })
    everyone = told.everyone
    for (const bot of bots) if (using.includes(bot.id)) chosen.add(bot.id)
  })

  const uses = (agentId: string) => told?.used.find((one) => one.agentId === agentId)?.uses ?? 0

  async function save() {
    if (told && (await asking.run(() => app.ask({ type: 'shareSkill', id, agentIds: [...chosen], everyone })))) onclose()
  }
</script>

<Dialog title={name} submitLabel={t.form.save} busy={asking.busy} {onclose} onsubmit={() => void save()} width={460}>
  <div class="flex flex-col">
    {#each bots as bot (bot.id)}
      <CheckRow
        name={bot.name}
        detail={t.prepared.usedTimes(uses(bot.id))}
        disabled={everyone}
        boxLast
        bind:checked={() => everyone || chosen.has(bot.id), (on) => (on ? chosen.add(bot.id) : chosen.delete(bot.id))}
      >
        {#snippet start()}<Bot agent={bot} size={36} still />{/snippet}
      </CheckRow>
    {/each}
    <div class="mt-2 border-t border-line pt-2">
      <CheckRow name={t.prepared.everyone} boxLast bind:checked={everyone}>
        {#snippet start()}<IconTile icon="users" tone="violet" size={36} />{/snippet}
      </CheckRow>
    </div>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  </div>
</Dialog>
