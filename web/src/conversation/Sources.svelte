<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only under an answer that something of the memory went with.
  const remembered = lazy(() => import('./Remembered.svelte'))
</script>

<script lang="ts">
  import { tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { AnswerSource } from '../lib/protocol'
  import Row from '../things/Row.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import { placeOfSource, rowOfSource } from './sources'

  type Props = { conversation: ConversationView; message: MessageView }
  let { conversation, message }: Props = $props()

  /** Sources shown before the person asks for the rest. */
  const FIRST = 3

  const app = useApp()
  /** Grows when something of the memory is changed here, to ask again. */
  let revision = $state(0)
  const asked = latest(() => {
    void revision
    const question = { type: 'sources' as const, conversationId: conversation.id, messageId: message.id }
    return () => app.ask(question)
  })
  let all = $state(false)
  const inMemory = (source: AnswerSource) => source.kind === 'note' || source.kind === 'page'
  const memories = $derived((asked.value ?? []).filter(inMemory))
  const sources = $derived((asked.value ?? []).filter((source) => !inMemory(source)))
  let list = $state<HTMLElement>()

  async function showAll() {
    all = true
    await tick()
    // The button pressed is gone.
    list?.children[FIRST]?.querySelector<HTMLElement>('button, a')?.focus({ preventScroll: true })
  }
</script>

{#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
{#if memories.length > 0}
  {#await remembered() then { default: Remembered }}<Remembered {memories} onchange={() => revision++} />{/await}
{/if}
{#if sources.length > 0}
  <ul class="mt-1 flex max-w-105 flex-col gap-3.5" aria-label={t.sources.label} bind:this={list}>
    {#each all ? sources : sources.slice(0, FIRST) as source (`${source.kind} ${source.id}`)}
      {const place = $derived(placeOfSource(source))}
      <li>
        <Row
          view={rowOfSource(source)}
          covers
          href={place?.file}
          onopen={place?.page ? () => (location.hash = place.page!) : undefined}
        >
          {#snippet end()}
            {#if place}<Icon name={more.chevronRight} size={18} class="flex-none text-muted" />{/if}
          {/snippet}
        </Row>
      </li>
    {/each}
  </ul>
  {#if !all && sources.length > FIRST}
    <Button class="flex h-11 items-center gap-2 self-start px-4" onclick={showAll}>{t.sources.more}<Icon name="chevronDown" size={16} /></Button>
  {/if}
{/if}
