<script lang="ts">
  import { tongueOf } from '../lib/tongue'
  import { useApp } from '../lib/app.svelte'
  import { plain } from '../lib/mention'
  import { t } from '../lib/page-texts'
  import type { Workspace } from '../lib/protocol'
  import type { HelpWords } from '../lib/words/pages/help-pt'
  import Button from '../ui/Button.svelte'
  import DialogHeader from '../ui/DialogHeader.svelte'
  import Icon from '../ui/Icon.svelte'
  import LinkRow from '../ui/LinkRow.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import SearchField from '../ui/SearchField.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import ReportProblem from './ReportProblem.svelte'
  import { destination, type Topic } from './topics'

  type Props = { workspace: Workspace; onclose: () => void }
  let { workspace, onclose }: Props = $props()

  const app = useApp()
  const titleId = $props.id()
  const load = {
    pt: () => import('../lib/words/pages/help-pt'),
    en: () => import('../lib/words/pages/help-en'),
    es: () => import('../lib/words/pages/help-es'),
  }[tongueOf(t.language)]

  let view = $state<'first' | 'answers' | 'tell'>('first')
  let asked = $state('')

  /** The answers that have every word typed, in their question or in what they say. */
  function found(words: HelpWords): Topic[] {
    const typed = plain(asked).split(/\s+/).filter(Boolean)
    return (Object.keys(words) as Topic[]).filter((topic) => {
      const said = plain(`${words[topic].name} ${words[topic].text}`)
      return typed.every((word) => said.includes(word))
    })
  }

  function go(href: string) {
    onclose()
    location.hash = href
  }
</script>

{#if view === 'tell'}
  <ReportProblem onback={() => (view = 'first')} {onclose} />
{:else}
  <Modal labelledby={titleId} {onclose}>
    <DialogHeader title={view === 'answers' ? t.helpDesk.how : t.helpDesk.title} id={titleId} {onclose} onback={view === 'answers' ? () => (view = 'first') : undefined} />
    <div class="flex min-h-0 flex-col gap-2 overflow-y-auto px-6 pb-6 max-mid:px-5">
      <SearchField label={t.helpDesk.ask} bind:value={asked} class="flex-none" />
      {#if view === 'first' && asked.trim() === ''}
        {#await load() then { default: words }}
          <LinkRow onclick={() => (view = 'answers')} icon="bookOpen" tone="blue" title={t.helpDesk.how} note={t.helpDesk.howNote(Object.keys(words).length)} />
        {/await}
        <LinkRow onclick={() => (view = 'tell')} icon={more.lifeBuoy} tone="red" title={t.helpDesk.tell} note={t.helpDesk.tellNote} />
      {:else}
        {#await load()}
          <Spinner label={t.helpDesk.how} />
        {:then { default: words }}
          <ul class="flex flex-col">
            {#each found(words) as topic (topic)}
              {const href = $derived(destination(topic, app, workspace))}
              <li class="border-b border-line last:border-b-0">
                <details class="group">
                  <summary class="flex min-h-13 cursor-pointer list-none items-center gap-3 font-medium">
                    <span class="min-w-0 flex-1">{words[topic].name}</span>
                    <Icon name={more.chevronRight} class="text-muted group-open:rotate-90" />
                  </summary>
                  <p class="pb-3 text-13 text-muted">{words[topic].text}</p>
                  {#if href}<Button class="mb-3 h-10 px-4.5 max-mid:h-11" onclick={() => go(href)}>{words[topic].go}</Button>{/if}
                </details>
              </li>
            {/each}
          </ul>
          {#if found(words).length === 0}<p class="py-3 text-13 text-muted" role="status">{t.helpDesk.none}</p>{/if}
        {:catch}
          <p class="py-3 text-13 text-muted" role="alert">{t.refusal.server}</p>
        {/await}
      {/if}
    </div>
  </Modal>
{/if}
