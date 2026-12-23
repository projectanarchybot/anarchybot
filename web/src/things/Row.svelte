<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Segments from '../ui/Segments.svelte'
  import Tag from '../ui/Tag.svelte'
  import type { RowView } from './describe'
  import type { Tone } from './kinds'

  /** What the first letter of who has no drawing stands on. Whole names, for Tailwind to find. */
  const LETTERS: Record<Tone, string> = {
    field: 'bg-field',
    blue: 'bg-blue-soft text-blue-ink',
    orange: 'bg-orange-soft text-orange-ink',
    violet: 'bg-violet-soft text-violet-ink',
    red: 'bg-red-soft text-red-ink',
    green: 'bg-green-soft text-green-ink',
    pink: 'bg-pink-soft text-pink-ink',
    yellow: 'bg-yellow-soft text-yellow-ink',
  }

  type Props = {
    view: RowView
    /** Touching the words: the form of the thing, or where it is kept. */
    onopen?: () => void
    /** Touching the words goes there instead, in another tab: a file that opens or comes down. */
    href?: string
    /** A box of its own on a phone, taller. */
    card?: boolean
    /** Touching anywhere in the row is touching its words, where the row opens one thing only. */
    covers?: boolean
    /** The title in as many lines as it takes, where it is a sentence with nowhere else to be read. */
    whole?: boolean
    /** Marks or unmarks; absent for who only reads. */
    onmark?: (done: boolean) => void
    /** Inside one card of a phone, where the first and the last round its corners. */
    edge?: { first: boolean; last: boolean }
    /** At the end of the line, after the word that ends it. */
    end?: Snippet
  }
  let { view, onopen, href, card = false, covers = false, whole = false, onmark, edge, end }: Props = $props()

  const lead = $derived(view.lead)
  const check = $derived(lead && 'check' in lead ? lead : undefined)
  /** A line of a list, one line where there is room; the others are a box of their own. */
  const plain = $derived(check !== undefined)
  const under = $derived(plain && narrow.current ? [view.end, view.sub].filter(Boolean).join(', ') : plain ? undefined : view.sub)
  const beside = $derived(plain && !narrow.current ? (view.end ?? view.sub) : view.end)
</script>

<div
  class={[
    'flex items-center gap-3',
    edge
      ? ['min-h-16 border-x border-line bg-panel px-4', edge.first && 'rounded-t-[22px] border-t', edge.last && 'rounded-b-[22px] border-b']
      : plain
        ? 'min-h-13 rounded-2xl px-3'
        : card
          ? 'min-h-18 rounded-[22px] border border-line bg-card px-3.5'
          : 'min-h-15 rounded-[18px] bg-field px-3.5',
    // Room above and under a title that took a second line.
    whole && 'py-2',
    covers && 'relative',
  ]}
>
  {#if check}
    <button
      type="button"
      class={['finger flex flex-none items-center justify-center rounded-full', narrow.current ? 'size-7' : 'size-6', check.check ? 'bg-green text-white' : 'border-[1.5px] border-outline']}
      aria-pressed={check.check}
      aria-label={t.things.mark(view.title)}
      disabled={!onmark}
      onclick={() => onmark?.(!check.check)}
    >
      {#if check.check}<Icon name="check" size={15} />{/if}
    </button>
  {:else if lead && 'letter' in lead}
    <span class={['flex size-9 flex-none items-center justify-center rounded-full font-semibold', LETTERS[lead.tone]]} aria-hidden="true">{lead.letter}</span>
  {:else if lead && 'icon' in lead}
    <IconTile icon={lead.icon} tone={lead.tone} />
  {/if}
  <div class="flex min-w-0 flex-1 flex-col gap-1">
    <svelte:element
      this={href ? 'a' : onopen ? 'button' : 'div'}
      type={onopen ? 'button' : undefined}
      role={onopen || href ? undefined : 'group'}
      {href}
      target={href ? '_blank' : undefined}
      rel={href ? 'noopener' : undefined}
      class={['flex min-h-11 min-w-0 items-center gap-3 text-left', covers && 'after:absolute after:inset-0 after:rounded-[18px]']}
      onclick={onopen}
    >
      <span class="flex min-w-0 flex-1 flex-col">
        <span class={[whole ? '[overflow-wrap:anywhere]' : 'truncate', 'text-15 max-mid:text-16', check?.check ? 'text-muted' : plain ? '' : 'font-semibold']}>{view.title}</span>
        {#if under}<span class="truncate text-13 text-muted">{under}</span>{/if}
      </span>
      {#if view.week}<span class="flex-none text-13 text-muted tabular-nums">{t.things.ofWeek(view.week.done, view.week.of)}</span>{/if}
      {#if beside && !(plain && narrow.current)}<span class={['flex-none tabular-nums', plain ? 'text-13 text-muted' : 'font-medium']}>{beside}</span>{/if}
    </svelte:element>
    {#if view.week}
      {const week = $derived(view.week)}
      <div class="pb-2"><Segments height="h-2.5" lit={Array.from({ length: Math.min(week.of, 14) }, (_, at) => at < week.done)} /></div>
    {/if}
  </div>
  {#if view.tag}<Tag tone={view.tag.tone}>{view.tag.text}</Tag>{/if}
  {@render end?.()}
</div>
