<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { monthSaid } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Fact } from '../lib/protocol'
  import Row from '../things/Row.svelte'
  import Button from '../ui/Button.svelte'
  import { SUBJECTS } from './origin'

  type Props = {
    facts: Fact[]
    /** Shown as what a search found, without the sentence that says what the part is. */
    searched: boolean
    onbring: (id: string) => void
  }
  let { facts, searched, onbring }: Props = $props()

  const now = Date.now()
</script>

<section class="flex flex-none flex-col gap-3 mid:aside-card mid:max-w-105">
  {#if !searched}
    <p class="text-13 text-muted">{t.about.forgottenNote}</p>
    {#if facts.length === 0}<p class="text-muted">{t.about.nothingForgotten}</p>{/if}
  {/if}
  {#each facts as fact (fact.id)}
    <Row view={{ lead: SUBJECTS[fact.subject], title: fact.text, sub: t.about.unusedSince(monthSaid(fact.usedAt, now)) }} card={narrow.current} whole>
      {#snippet end()}
        <Button class="h-11 px-3" aria-label={`${t.about.bringBack}: ${fact.text}`} onclick={() => onbring(fact.id)}>{t.about.bringBack}</Button>
      {/snippet}
    </Row>
  {/each}
</section>
