<script lang="ts">
  import AnswerButtons from '../conversation/AnswerButtons.svelte'
  import { sends } from '../conversation/describe'
  import { narrow, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Request } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Button from '../ui/Button.svelte'

  type Props = { request: Request }
  let { request }: Props = $props()

  const app = useApp()
  const approval = $derived(request.approval)
  const out = $derived(sends(approval))
  const step = $derived(approval.kind === 'step')

  async function openConversation(toWrite = false) {
    // A conversation is shown under its own project.
    await app.changeProject(request.projectId)
    app.wantsToWrite = toWrite
    location.hash = conversationHref(request.conversationId)
  }
</script>

{#snippet other()}
  {#if narrow.current}
    <Button class="h-12 flex-1" onclick={() => void openConversation()}>{t.requests.read}</Button>
  {:else}
    <Button class="h-11 flex-1" onclick={() => void openConversation(true)}>{t.requests.change}</Button>
  {/if}
{/snippet}

<!-- A request answered away from its conversation, in the verbs of what is asked. -->
<AnswerButtons
  {approval}
  conversationId={request.conversationId}
  home={{
    allow: out ? t.send : step ? t.goOn : t.authorize,
    refuse: out ? t.requests.dontSend : step ? t.stopHere : t.requests.dontAuthorize,
    other,
  }}
/>
