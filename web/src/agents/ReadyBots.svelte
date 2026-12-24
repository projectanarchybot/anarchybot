<script module lang="ts">
  import type { ReadyBot } from '../lib/protocol'

  export type PickedBot = ReadyBot & { name: string; job: string; instructions: string }
</script>

<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import { newConversationHref, newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Examples from '../ui/Examples.svelte'

  type Props = {
    workspace: Workspace
    /** Takes the one chosen to fill a form with, instead of making it at once. */
    onpick?: (bot: PickedBot) => void
  }
  let { workspace, onpick }: Props = $props()

  const app = useApp()
  const making = new Asking()
  let ready = $state.raw<ReadyBot[]>([])
  let made = $state.raw<{ agentId: string; first: string }>()

  app.ask({ type: 'readyBots' }).then(
    (bots) => (ready = bots),
    () => {},
  )

  // One that is already in the team, by its name, is not offered again.
  const offered = $derived.by(() => {
    const taken = new Set(choosable(workspace.agents).map((one) => one.name.toLowerCase()))
    return ready.filter((bot) => !taken.has(t.laterBots.bots[bot.key].name.toLowerCase()))
  })

  async function make(key: string) {
    const bot = offered.find((one) => one.key === key)!
    const { name, job, instructions, first } = t.laterBots.bots[bot.key]
    if (onpick) return onpick({ ...bot, name, job, instructions })
    const agentId = newId()
    const added = await making.run(() =>
      app.ask({ type: 'addBot', agentId, ready: bot.key, name, role: job, instructions, shape: bot.shape, color: bot.color }),
    )
    if (added) made = { agentId, first }
  }

  // The answer may come before the team that has it, and without the bot there nothing would be sent.
  $effect(() => {
    if (!made || !workspace.agents.some((one) => one.id === made!.agentId)) return
    app.newRequest = made.first
    location.hash = newConversationHref(made.agentId)
    made = undefined
  })
</script>

{#if offered.length > 0}
  <section class="flex flex-col gap-2" aria-labelledby="ready-bots">
    <h3 class="text-15 font-semibold" id="ready-bots">{t.laterBots.title}</h3>
    {#if making.failure}<Alert>{making.failure}</Alert>{/if}
    <Examples
      label={t.laterBots.title}
      examples={offered.map((bot) => ({ key: bot.key, agent: bot, name: t.laterBots.bots[bot.key].name, detail: t.laterBots.bots[bot.key].job }))}
      onuse={(key) => void make(key)}
    />
  </section>
{/if}
