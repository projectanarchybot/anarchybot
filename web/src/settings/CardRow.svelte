<script lang="ts">
  import type { Component, Snippet } from 'svelte'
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
    /** The card the row opens in a window. Its address and the search of the settings open it too. */
    name: Findable
    card: Snippet
    /** The word of its button. Without one the whole row opens it. */
    button?: string
    /** The address asks for the card. */
    asked?: boolean
  }
  let { title, detail, name, card, button, asked = false }: Props = $props()

  const id = $props.id()
  let open = $state(false)
  // A value and not a signal: closing forgets the search, which must not open again what the address still asks.
  const pointed = $derived(sought.name === name || asked)
  $effect(() => {
    // Another card pointed at closes this one. The mark of a card fading, as focus moves inside it, does not.
    if (pointed) open = true
    else if (sought.name) open = false
  })
  const close = () => {
    open = false
    if (sought.name === name) sought.name = undefined
  }
</script>

<ItemRow {title} {detail} wrap wholeTitle onopen={button ? undefined : () => (open = true)}>
  {#snippet end()}
    {#if button}
      <Button class="h-10 flex-none px-4 max-mid:h-11" aria-label={`${button}: ${title}`} onclick={() => (open = true)}>{button}</Button>
    {:else}
      <Icon name={more.chevronRight} size={20} class="flex-none text-muted" />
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
