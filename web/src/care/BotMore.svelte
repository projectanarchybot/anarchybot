<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { untilAt } from './hours'
  import RetireDialog from './RetireDialog.svelte'

  type Item = { name: string; chosen: () => void }
  /** `first` is what else the page of the bot offers, before what looks after it. */
  type Props = { agent: Agent; main: boolean; first: Item[]; onretired: () => void }
  let { agent, main, first, onretired }: Props = $props()

  const app = useApp()
  const hidden = $derived(app.order.hidden?.includes(agent.id) === true)
  let retiring = $state(false)
  let failure = $state<string>()

  function ask(command: Parameters<typeof app.ask>[0]) {
    failure = undefined
    app.ask(command).catch((error: unknown) => (failure = why(error)))
  }

  const items = $derived(
    agent.retired
      ? [{ name: t.teamCare.bringBack, chosen: () => ask({ type: 'bringBack', agentId: agent.id }) }]
      : [
          agent.pausedUntil === undefined
            ? { name: t.teamCare.pauseTomorrow, chosen: () => ask({ type: 'pause', agentIds: [agent.id], until: untilAt('tomorrow', now()) }) }
            : { name: t.teamCare.resume, chosen: () => ask({ type: 'pause', agentIds: [agent.id] }) },
          // The one the person talks to first is never out of the lists nor out of work.
          ...(main
            ? []
            : [
                {
                  name: hidden ? t.teamCare.showInList : t.teamCare.hide,
                  chosen: () => ask({ type: 'hide', agentIds: [agent.id], hidden: !hidden }),
                },
                { name: t.teamCare.retireMenu, chosen: () => (retiring = true) },
              ]),
        ],
  )
</script>

<RowMenu label={t.teamCare.more} size={44} items={[...first, ...items]} />
{#if failure}<Alert>{failure}</Alert>{/if}
{#if retiring}
  <RetireDialog
    {agent}
    onclose={() => (retiring = false)}
    onretired={() => {
      retiring = false
      onretired()
    }}
  />
{/if}
