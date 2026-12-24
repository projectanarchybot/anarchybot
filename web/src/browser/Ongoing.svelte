<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import RepeatCard from './RepeatCard.svelte'
  import type { BrowserSession } from './session.svelte'
  import TeachCard from './TeachCard.svelte'

  type Props = { session: BrowserSession; agent: Agent }
  let { session, agent }: Props = $props()
</script>

<!-- What is under way in the browser: something being shown, or something being repeated. -->
{#if session.teaching}
  <TeachCard name={agent.name} steps={session.teaching.steps} since={session.teaching.since} send={session.send} />
{/if}
{#if session.page.replay}<RepeatCard {agent} replay={session.page.replay} send={session.send} />{/if}
