<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import { sought, type Findable } from './finding.svelte'
  import ItemRow from './ItemRow.svelte'

  type Props = {
    title: string
    detail: string
    /** The cards the row opens in a window. Their addresses and the search of the settings open it too. */
    names: readonly Findable[]
    card: Snippet
    /** The word of its button. Without one the whole row opens it. */
    button?: string
    /** The address asks for one of the cards. */
    asked?: boolean
    onclose?: () => void
  }
  let { title, detail, names, card, button, asked = false, onclose }: Props = $props()

  const id = $props.id()
  let open = $state(false)
  const mine = (name: Findable | undefined) => name !== undefined && names.includes(name)
  // A value and not a signal: closing forgets the search, which must not open again what the address still asks.
  const pointed = $derived(mine(sought.name) || asked)
  $effect(() => {
    // Another card pointed at closes this one. The mark of a card fading, as focus moves inside it, does not.
    if (pointed) open = true
    else if (sought.name) open = false
  })
  const close = () => {
    open = false
    if (mine(sought.name)) sought.name = undefined
    onclose?.()
  }
</script>

<ItemRow {title} {detail} wrap wholeTitle onopen={button ? undefined : () => (open = true)}>
  {#snippet end()}
    {#if button}
      <Button class="h-11 flex-none px-4" aria-label={`${button}: ${title}`} onclick={() => (open = true)}>{button}</Button>
    {:else}
      <Icon name={more.chevronRight} size={18} class="flex-none text-muted" />
    {/if}
  {/snippet}
</ItemRow>

{#if open}
  <Modal labelledby={id} width={520} onclose={close}>
    <div class="flex min-h-0 flex-col gap-2 overflow-y-auto p-3">
      <!-- The card says its own name: this one is for who does not see it. -->
      <span class="sr-only" {id}>{title}</span>
      <div class="flex justify-end"><IconButton icon="x" label={t.close} onclick={close} /></div>
      {@render card()}
    </div>
  </Modal>
{/if}
