<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { ShownCode } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** The code by which a serious request is answered from a chat, asked for when it is wanted. */
  let { approvalId }: { approvalId: string } = $props()

  const app = useApp()
  const asking = new Asking()
  let told = $state.raw<{ code?: ShownCode }>()

  const show = () => asking.run(async () => (told = await app.ask({ type: 'answerCode', approvalId })))
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
<div class="flex flex-col items-start gap-1" role="status">
  {#if told?.code}
    <p class="text-22 font-semibold tracking-widest tabular-nums">{told.code.code.slice(0, 3)} {told.code.code.slice(3)}</p>
    <p class="text-13 text-muted">{t.answerCode.note}</p>
  {:else}
    {#if told}<p class="text-13 text-muted">{t.answerCode.none}</p>{/if}
    <Button look="quiet" class="h-11 px-0" inert={asking.busy} onclick={() => void show()}>{t.answerCode.show}</Button>
  {/if}
</div>
