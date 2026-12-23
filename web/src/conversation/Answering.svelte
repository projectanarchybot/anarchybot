<script lang="ts">
  import { untrack } from 'svelte'
  import type { MessageView } from '../lib/conversation.svelte'
  import Visor from '../ui/Visor.svelte'
  import { doing } from './describe'

  /** For how long a step has to last to be said, and its sentence stays once it ended. */
  const WORTH_SAYING_MS = 400

  type Props = { message: MessageView }
  let { message }: Props = $props()

  const running = $derived(message.steps.findLast((step) => step.status === 'running'))
  const id = $derived(running?.id)
  // Who comes back in the middle of a step is told of it at once.
  let said = $state.raw(untrack(() => running))

  $effect(() => {
    void id
    const next = untrack(() => running)
    if (next?.id === untrack(() => said?.id)) return
    const timer = setTimeout(() => (said = next), WORTH_SAYING_MS)
    return () => clearTimeout(timer)
  })
</script>

<!-- The list of the steps and the pill already say it to whoever cannot see: this says nothing more. -->
{#if said && !message.coming}
  <div class="flex items-center gap-2.5" aria-hidden="true">
    <Visor small />
    <span class="min-w-0 truncate text-15 leading-[22px] font-medium text-green-ink">{doing(said)}</span>
  </div>
{:else if message.blocks.length === 0}
  <Visor />
{/if}
