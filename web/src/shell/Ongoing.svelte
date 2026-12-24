<!-- What goes on while the person writes or looks elsewhere: the meeting being noted and the call. -->
<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const callBar = lazy(() => import('../calls/CallBar.svelte'))
  const elsewhere = lazy(() => import('../calls/Elsewhere.svelte'))
  const notingCard = lazy(() => import('../noting/NotingCard.svelte'))
  const notingBar = lazy(() => import('../noting/NotingBar.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'

  /** The conversation on screen, when one is: the meeting noted in it shows as its whole card. */
  let { conversationId }: { conversationId?: string } = $props()

  const app = useApp()
</script>

{#if app.notetaking}
  {const noting = $derived(app.notetaking!)}
  {#if noting.conversationId === conversationId}
    {#await notingCard() then { default: NotingCard }}<NotingCard {noting} />{/await}
  {:else}
    {#await notingBar() then { default: NotingBar }}<NotingBar {noting} />{/await}
  {/if}
{/if}
{#if app.call}
  {const call = $derived(app.call!)}
  {#await callBar() then { default: CallBar }}<CallBar {call} />{/await}
{:else if app.phone.ongoing}
  {const ongoing = $derived(app.phone.ongoing!)}
  {#await elsewhere() then { default: Elsewhere }}<Elsewhere {ongoing} />{/await}
{/if}
