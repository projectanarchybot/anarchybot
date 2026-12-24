<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { AutomationEvent } from '../lib/protocol'
  import { hangFrom } from '../ui/hang'
  import Icon from '../ui/Icon.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import { WORD_LOOK } from '../ui/wordLook'
  import { LOOKS } from './plan'

  type Said = { lead: string; word: string }
  type Props = {
    value: AutomationEvent
    /** What can be chosen, each as it is said. */
    events: readonly [AutomationEvent, Said][]
    word: string
    onchoose: (event: AutomationEvent) => void
  }
  let { value, events, word, onchoose }: Props = $props()

  const words = $derived(t.automations)
  const items = $derived(
    events.map(([event, said]) => ({
      name: `${said.lead} ${said.word}`.trim(),
      ...LOOKS[event],
      checked: event === value,
      chosen: () => onchoose(event),
    })),
  )
</script>

<!-- The events are many and each has its drawing, so they are chosen in a menu. -->
<RowMenu label={words.event} {items} width={420} place={hangFrom}>
  {#snippet trigger(menu: string)}
    <button type="button" class={['relative inline-flex min-w-0 items-center', WORD_LOOK]} aria-label={`${words.event}: ${word}`} aria-haspopup="true" popovertarget={menu}>
      <span class="truncate">{word}</span>
      <Icon name="chevronDown" size={16} class="pointer-events-none absolute right-3.5 text-muted" />
    </button>
  {/snippet}
</RowMenu>
