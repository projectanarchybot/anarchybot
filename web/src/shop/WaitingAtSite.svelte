<script lang="ts">
  import type { Snippet } from 'svelte'
  import Button from '../ui/Button.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import type { Step } from './linking.svelte'
  import { s } from './words'

  /** The wait while the person signs in on the page of a service, in the other tab. */
  type Props = { step: Extract<Step, { at: 'waiting' }>; name: string; onagain: () => void; children?: Snippet }
  let { step, name, onagain, children }: Props = $props()
</script>

<div class="flex flex-col gap-3" role="status">
  <p class="flex items-center gap-2 font-semibold">{#if !step.closed}<Spinner />{/if}{s.finish(name)}</p>
  {#if step.blocked}
    <a class="flex h-11 items-center self-start rounded-full border border-outline px-4.5 font-medium" href={step.path} target="_blank" rel="noopener">{s.openSite(step.host)}</a>
  {/if}
  {#if step.closed}
    <p class="text-13 text-muted">{s.closed}</p>
    <Button class="h-11 self-start px-4.5" onclick={onagain}>{s.tryAgain}</Button>
  {/if}
  {@render children?.()}
</div>
