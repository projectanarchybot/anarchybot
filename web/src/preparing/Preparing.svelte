<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import type { Workspace } from '../lib/protocol'
  import AccountStep from './AccountStep.svelte'
  import CareStep from './CareStep.svelte'
  import CheckStep from './CheckStep.svelte'
  import FirstBot from './FirstBot.svelte'
  import PhoneStep from './PhoneStep.svelte'
  import PlacesStep from './PlacesStep.svelte'
  import ReadyStep from './ReadyStep.svelte'
  import { ServerState } from './server.svelte'

  /** `step` is where the preparing is: the five, the server ready, and the first bot. */
  type Props = { workspace: Workspace; step: number }
  let { workspace, step }: Props = $props()

  const server = new ServerState()
  const STEPS = [CheckStep, AccountStep, PlacesStep, PhoneStep, CareStep, ReadyStep]
  const Shown = $derived(STEPS[step])
</script>

{#if Shown}
  <Shown {server} />
{:else}
  <FirstBot {workspace} back={narrow.current ? undefined : () => void server.go(5)} />
{/if}
