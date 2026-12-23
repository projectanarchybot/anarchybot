<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { callHref } from '../lib/route'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'
  import type { CallSession } from './session.svelte'

  /** The call that goes on, while the person looks at something else. */
  let { call }: { call: CallSession } = $props()

  const app = useApp()
  const agent = $derived(app.agent(call.agentId))
</script>

<Pill title={t.call.ongoing(agent.name)} detail="{t.call.states[call.state]} {stopwatch(call.time)}">
  {#snippet lead()}<Bot {agent} size={40} state="listening" />{/snippet}
  {#snippet end()}
    <span class="flex text-white">
      <IconButton icon={more.phone} label={t.call.back} size={44} href={callHref(call.conversationId)} />
      <IconButton icon={more.phoneOff} label={t.call.hangUp} size={44} onclick={() => call.hangUp()} />
    </span>
  {/snippet}
</Pill>
