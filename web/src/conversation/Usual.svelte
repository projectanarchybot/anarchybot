<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import Suggestion from './Suggestion.svelte'

  /**
   * What one may ask with a touch after only greeting, as the server finds it in what one asked
   * before. Where there is none, what would be there without it.
   */
  type Props = { conversationId: string; onuse: (text: string) => void; children: Snippet }
  let { conversationId, onuse, children }: Props = $props()

  const app = useApp()
  let requests = $state.raw<string[]>([])

  $effect(() => {
    // Nothing to say of a failure: these are only a shortcut.
    app.ask({ type: 'usual', conversationId }).then(
      (found) => (requests = found),
      () => undefined,
    )
  })
</script>

{#each requests as text (text)}
  <Suggestion {text} {onuse} />
{:else}
  {@render children()}
{/each}
