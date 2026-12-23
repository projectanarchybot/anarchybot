<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Fact, KnownQuestion } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Tag from '../ui/Tag.svelte'
  import { originOf, SUBJECTS } from './origin'

  type Props = {
    facts: Fact[]
    /** Shown as what a search found, so an empty list says nothing. */
    searched: boolean
    onask: (question: KnownQuestion) => void
    oncorrect: (fact: Fact) => void
    onforget: (id: string) => void
  }
  let { facts, searched, onask, oncorrect, onforget }: Props = $props()

  const app = useApp()
  const now = Date.now()

  const groups = $derived(
    Object.entries(SUBJECTS).flatMap(([subject, look]) => {
      const of = facts.filter((fact) => fact.subject === subject)
      return of.length === 0 ? [] : [{ subject: subject as Fact['subject'], look, of }]
    }),
  )

  const confirm = (id: string) => onask({ type: 'confirmFact', id })
  const pin = (fact: Fact) => onask({ type: 'pinFact', id: fact.id, pinned: !fact.pinned })

  function menuOf(fact: Fact) {
    const conversation = fact.conversation
    return [
      ...(fact.confirmed ? [] : [{ name: t.about.thatsIt, icon: 'check' as const, chosen: () => confirm(fact.id) }]),
      { name: t.about.correct, icon: 'pencil' as const, chosen: () => oncorrect(fact) },
      { name: fact.pinned ? t.about.stopRemembering : t.about.remember, icon: more.pin, chosen: () => pin(fact) },
      ...(conversation
        ? [{ name: t.about.seeConversation, icon: 'messageCircle' as const, chosen: () => (location.hash = conversationHref(conversation.id)) }]
        : []),
      { name: t.about.forget, icon: 'trash' as const, danger: true, chosen: () => onforget(fact.id) },
    ]
  }
</script>

<!-- What the bots know, by subject. On a phone each subject is a card, and what can be done is under the dots. -->
{#snippet supposed(fact: Fact)}
  {#if !fact.confirmed}<Tag tone="yellow">{t.about.supposed}</Tag>{/if}
{/snippet}

{#snippet actions(fact: Fact)}
  {#if !fact.confirmed && !narrow.current}
    <Button class="h-9 px-3.5" onclick={() => confirm(fact.id)}>{t.about.thatsIt}</Button>
  {/if}
  {#if fact.pinned}
    <IconButton icon={more.pin} label={t.about.pinned(fact.text)} look={narrow.current ? 'tinted' : 'marked'} size={40} iconSize={17} pressed onclick={() => pin(fact)} />
  {/if}
  <RowMenu label={t.about.more(fact.text)} look="muted" size={narrow.current ? 44 : 40} iconSize={narrow.current ? 20 : 18} items={menuOf(fact)}>
    {#snippet header()}
      <p class="text-18 font-semibold">{fact.text}</p>
      <p class="text-13 text-muted">{originOf(fact, app, now)}</p>
    {/snippet}
  </RowMenu>
{/snippet}

{#if facts.length === 0 && !searched}<p class="px-1 py-2 text-muted">{t.about.nothingKnown}</p>{/if}
{#each groups as { subject, look, of } (subject)}
  {#if narrow.current}
    <section class="flex flex-none flex-col gap-2">
      <h2 class="px-1 text-13 font-medium text-muted">{t.about.subjects[subject]}</h2>
      <ul class="rounded-[22px] border border-line bg-card py-1 pr-1.5 pl-4">
        {#each of as fact (fact.id)}
          <li class="flex items-center gap-2 py-2.5">
            <div class="flex min-w-0 flex-1 flex-col gap-0.5">
              <p class="text-16 leading-5.75 [overflow-wrap:anywhere]">{fact.text}</p>
              <p class="flex flex-wrap items-center gap-2 text-13 text-muted">{originOf(fact, app, now, true)} {@render supposed(fact)}</p>
            </div>
            {@render actions(fact)}
          </li>
        {/each}
      </ul>
    </section>
  {:else}
    <section class="flex flex-none gap-3.5">
      <IconTile icon={look.icon} tone={look.tone} size={40} />
      <div class="min-w-0 flex-1">
        <h2 class="text-16 font-semibold leading-10">{t.about.subjects[subject]}</h2>
        <ul>
          {#each of as fact (fact.id)}
            <li class="flex min-h-14 items-center gap-1">
              <div class="min-w-0 flex-1">
                <p class="flex items-center gap-2 text-15 font-medium leading-5.25"><span class="min-w-0 [overflow-wrap:anywhere]">{fact.text}</span>{@render supposed(fact)}</p>
                <p class="text-13 text-muted">{originOf(fact, app, now)}</p>
              </div>
              {@render actions(fact)}
            </li>
          {/each}
        </ul>
      </div>
    </section>
  {/if}
{/each}
