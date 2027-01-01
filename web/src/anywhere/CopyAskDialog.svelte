<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Window from '../ui/Window.svelte'

  type Props = { asked: { id: string; label: string; replaces: string } }
  let { asked }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** Closed without an answer: the other computer goes on waiting until the asking runs out. */
  let left = $state('')

  const answer = (yes: boolean) => void asking.run(() => app.ask({ type: 'answerCopyAsk', id: asked.id, yes }))
</script>

{#if left !== asked.id}
  <Window title={t.restore.askTitle} onclose={() => (left = asked.id)} onsubmit={() => answer(true)}>
    <!-- It may open while the person is typing: the focus is on no button, so that no key answers for them. -->
    <p class="leading-[22px] outline-none" tabindex="-1" data-autofocus>{t.restore.askText(asked.label)}</p>
    <p class="leading-[22px]">{t.restore.replaces(asked.label, asked.replaces)}</p>
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#snippet actions()}
      <Button look="quiet" onclick={() => answer(false)}>{t.restore.no}</Button>
      <Button look="strong" type="submit" aria-busy={asking.busy}>{t.restore.yes}</Button>
    {/snippet}
  </Window>
{/if}
