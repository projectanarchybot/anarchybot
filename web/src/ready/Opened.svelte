<script lang="ts">
  import type { Workspace } from '../lib/protocol'
  import Receive from '../sharing/Receive.svelte'
  import type { ReadyCardData } from './catalogue'
  import { may } from './may'
  import PutDialog from './PutDialog.svelte'
  import type { Shelf } from './shelf.svelte'
  import { r } from './words'

  /** A ready thing being put: a bot is received as any other, the rest is read and accepted. */
  type Props = { card: ReadyCardData; shelf: Shelf; workspace: Workspace; onclose: () => void }
  let { card, shelf, workspace, onclose }: Props = $props()
</script>

{#if card.bot}
  <Receive picked={[{ path: 'bot.json', text: card.file }]} ready={card.ready.key} note={[r.canDo(card.name, may(card, r.may)), ...shelf.needs(card)].join(' ')} {onclose} />
{:else}
  <PutDialog {card} {workspace} needs={shelf.needs(card)} {onclose} />
{/if}
