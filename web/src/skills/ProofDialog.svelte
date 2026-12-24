<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { parsePage } from '../lib/markdown'
  import type { Proved } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Ask from '../ui/Ask.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'

  /** What each example gives today and with the change, one at a time. Nothing is changed here. */
  type Props = { proposalId: string; onuse: () => void; onclose: () => void }
  let { proposalId, onuse, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  let proved = $state.raw<Proved[]>()
  let at = $state(0)

  // svelte-ignore state_referenced_locally
  void asking.run(async () => (proved = await app.ask({ type: 'proveSkill', proposalId })))

  const one = $derived(proved?.[at])
  const plain = (text: string) => text.replace(/\s+/g, ' ').trim()
</script>

{#snippet side(label: string, text: string, marked: boolean, differs: boolean)}
  <section class={['flex flex-col gap-2 rounded-[20px] bg-field p-4', marked && 'border-2 border-blue']} aria-label={label}>
    <div class="flex items-center gap-2">
      <h3 class="min-w-0 flex-1 font-semibold">{label}</h3>
      {#if differs}<Tag tone="blue">{t.skills.different}</Tag>{/if}
    </div>
    <div class="min-w-0 [overflow-wrap:anywhere]"><Markdown blocks={parsePage(text)} /></div>
  </section>
{/snippet}

<Ask title={one?.title ?? t.skills.prove} {onclose}>
  {#if asking.failure}
    <Alert>{asking.failure}</Alert>
  {:else if proved && one}
    <div class="flex items-center gap-2">
      <span class="min-w-0 flex-1 text-13 text-muted tabular-nums">{t.skills.exampleOf(at + 1, proved.length)}</span>
      <IconButton icon="chevronLeft" label={t.skills.previousExample} size={40} disabled={at === 0} onclick={() => (at -= 1)} />
      <IconButton icon={more.chevronRight} label={t.skills.nextExample} size={40} disabled={at === proved.length - 1} onclick={() => (at += 1)} />
    </div>
    {@render side(t.skills.today, one.before, false, false)}
    {@render side(t.skills.changed, one.after, true, plain(one.before) !== plain(one.after))}
  {:else}
    <span class="self-center"><Spinner label={t.skills.proving} /></span>
  {/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.skills.leaveAsIs}</Button>
    <Button look="strong" class="h-10 px-4.5" onclick={proved ? onuse : undefined}>{t.skills.useNew}</Button>
  {/snippet}
</Ask>
