<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  type Props = {
    /** Of the message answered. */
    id: string
    /** Puts the text in the reply; without one, an empty reply is begun. Nothing is sent here. */
    onpick: (text?: string) => void
  }
  let { id, onpick }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  /** Asked only when the person asks, since a bot is paid to think of them. */
  let replies = $state.raw<string[]>()

  const think = () => void asking.run(async () => (replies = await app.ask({ type: 'mailReplies', id })))
</script>

<div class="flex flex-none flex-col gap-2">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if replies}
    {#each replies as reply, index (index)}
      <Button look="outline" class="min-h-12 px-4 py-2 text-left [overflow-wrap:anywhere]" onclick={() => onpick(reply)}>{reply}</Button>
    {/each}
    <Button class="h-12" onclick={() => onpick()}>{t.mailPage.otherReply}</Button>
    <p class="text-13 text-muted">{t.mailPage.repliesHelp}</p>
  {:else}
    <div class="flex gap-2">
      <Button class="h-12 flex-1" onclick={() => onpick()}>{t.mailPage.reply}</Button>
      <Button class="h-12 flex-1" aria-busy={asking.busy} onclick={think}>{asking.busy ? t.mailPage.thinking : t.mailPage.replies}</Button>
    </div>
  {/if}
</div>
