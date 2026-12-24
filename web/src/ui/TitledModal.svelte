<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from '../lib/app.svelte'
  import type { AgentColor } from '../lib/protocol'
  import GrabHandle from './GrabHandle.svelte'
  import Icon from './Icon.svelte'
  import type { IconSource } from './icons'
  import Modal from './Modal.svelte'

  type Props = {
    title: string
    /** Drawn before the title. */
    icon?: { name: IconSource; color: AgentColor }
    /** What the card is of, where the title does not say it: only read aloud. */
    about?: string
    onclose: () => void
    children: Snippet
  }
  let { title, icon, about, onclose, children }: Props = $props()

  const titleId = $props.id()
</script>

<!-- A narrow card over the page that begins with its title. -->
<Modal labelledby={titleId} width={420} {onclose}>
  {#if narrow.current}<GrabHandle />{/if}
  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto p-6 max-mid:px-5">
    <header class="flex items-center gap-3">
      {#if icon}<Icon name={icon.name} color={icon.color} size={32} />{/if}
      <h2 class={['min-w-0 font-semibold', icon ? 'text-18' : 'text-20']} id={titleId}>{#if about}<span class="sr-only">{about}: </span>{/if}{title}</h2>
    </header>
    {@render children()}
  </div>
</Modal>
