<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import type { Proposal } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Difference from '../ui/Difference.svelte'

  type Props = { proposal: Proposal }
  let { proposal }: Props = $props()

  const app = useApp()
  const answering = new Asking()
  const agent = $derived(app.agent(proposal.agentId))

  let comparing = $state(false)
  const now = latest(() => {
    const id = comparing ? proposal.pageId : undefined
    return id === undefined ? undefined : () => app.ask({ type: 'memoryPage', id })
  })

  function answer(keep: boolean) {
    // Over a page that changed meanwhile, keeping says which text is meant.
    const text = keep && proposal.stale ? proposal.text : undefined
    void answering.run(() => app.ask({ type: 'answerProposal', id: proposal.id, keep, text }))
  }
</script>

<article class="card flex-none gap-3! p-4!">
  <div class="flex items-center gap-2.5">
    <AgentBadge {agent} size={32} />
    <h2 class="font-semibold">{t.memoryPage.wantsToKeep(agent.name)}</h2>
  </div>
  <div class="flex flex-col gap-1">
    <p class="text-13 text-muted">{proposal.title ?? t.memoryPage.wantsNote}</p>
    <p class="max-h-48 overflow-y-auto whitespace-pre-wrap [overflow-wrap:anywhere]">{proposal.text}</p>
  </div>
  {#if proposal.stale}<p class="text-13 text-orange-ink">{t.memoryPage.stale}</p>{/if}
  {#if proposal.pageId}
    <button type="button" class="self-start text-13 font-medium text-blue-ink" aria-expanded={comparing} onclick={() => (comparing = !comparing)}>
      {t.memoryPage.compare}
    </button>
    {#if now.value}<Difference before={now.value.text} after={proposal.text} label={t.memoryPage.compare} />{/if}
  {/if}
  {#if answering.failure}<Alert>{answering.failure}</Alert>{/if}
  {#if app.participates}
    <!-- Under a thumb, to keep is on the right. -->
    <div class="flex gap-2 max-mid:flex-row-reverse">
      <Button look="strong" class="h-10 px-4.5 max-mid:h-12 max-mid:flex-1" aria-busy={answering.busy} onclick={() => answer(true)}>
        {proposal.stale ? t.memoryPage.keepAnyway : t.memoryPage.keep}
      </Button>
      <Button look={narrow.current ? 'outline' : 'quiet'} class="h-10 px-4.5 max-mid:h-12 max-mid:flex-1" onclick={() => answer(false)}>
        {t.memoryPage.discard}
      </Button>
    </div>
  {/if}
</article>
