<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import type { Workspace } from '../lib/protocol'
  import { MORE, newPageHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Notes from './Notes.svelte'
  import PageView from './PageView.svelte'
  import ProposalCard from './ProposalCard.svelte'
  import Tree from './Tree.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  /** Another one when the memory changed, or when it is that of another project. */
  const revision = $derived(`${workspace.project?.id} ${workspace.memoryRev}`)
  const asked = latest(() => {
    void revision
    return () => app.ask({ type: 'memory' })
  })
  const memory = $derived(asked.value)

  const route = $derived(app.route.page === 'memory' ? app.route : undefined)
  /** With room beside the tree, the first page shows until another is chosen. */
  const id = $derived(route?.id ?? (narrow.current || route?.notes ? undefined : memory?.pages[0]?.id))
  const open = $derived(id !== undefined || route?.notes !== undefined)
  const proposals = $derived(memory?.proposals ?? [])
</script>

{#snippet add()}
  {#if app.participates}<IconButton icon="plus" label={t.memoryPage.add} look={narrow.current ? 'outline' : 'field'} size={narrow.current ? 44 : 36} href={newPageHref()} />{/if}
{/snippet}

<!-- On a phone, the list shows every proposal and a page only its own. -->
{#snippet cards()}
  {#each narrow.current && open ? proposals.filter((one) => one.pageId === id) : proposals as proposal (proposal.id)}
    <ProposalCard {proposal} />
  {/each}
{/snippet}

{#snippet tree()}
  {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
  {#if memory}
    <Tree {memory} selected={id} notesOf={route?.notes} between={narrow.current ? cards : undefined} />
  {/if}
{/snippet}

{#snippet shown()}
  {#if route?.notes !== undefined}
    {#key route.notes}<Notes agentId={route.notes} {revision} />{/key}
    <!-- What waits stays in sight beside the notes too. -->
    {#if !narrow.current && proposals.length > 0}
      <div class="flex w-70 flex-none flex-col gap-3 overflow-y-auto max-wide:hidden">{@render cards()}</div>
    {/if}
  {:else if id !== undefined && memory}
    {#key id}
      <PageView {id} suggestedTitle={route?.suggestedTitle} pages={memory.pages} {revision} proposals={cards} />
    {/key}
  {:else if !narrow.current}
    <main class="flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-6 rounded-[24px] surface">
      {@render cards()}
    </main>
  {/if}
{/snippet}

{#if narrow.current}
  {#if open}
    <div class="flex h-full w-full flex-col">{@render shown()}</div>
  {:else}
    <SectionPage title={t.memory} back={MORE} aside={add}>
      <div class="flex flex-col gap-3">{@render tree()}</div>
    </SectionPage>
  {/if}
{:else}
  <aside class="flex w-75 flex-none flex-col overflow-hidden rounded-[24px] surface" aria-label={t.memory}>
    <header class="flex flex-none items-center gap-2 px-5 pt-5 pb-3">
      <h2 class="min-w-0 flex-1 text-22 font-semibold">{t.memory}</h2>
      {@render add()}
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-3.5 pb-4">{@render tree()}</div>
  </aside>
  {@render shown()}
{/if}
