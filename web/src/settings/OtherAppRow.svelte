<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Tell } from '../lib/protocol'
  import TellCard from '../ties/TellCard.svelte'
  import CardRow from './CardRow.svelte'

  /** The other system that is told when something of the person ends, one channel among the others. */
  const app = useApp()
  let tell = $state.raw<Tell>()
  // The line says nothing of it until the server answers; the card in the window says why it did not.
  const look = () => void app.ask({ type: 'tell' }).then((answer) => (tell = answer), () => {})
  onMount(look)

  const detail = $derived(!tell ? t.settingsPage.loading : tell.telling ? t.ties.tell.to(tell.telling.host) : t.notices.notConnected)
</script>

<CardRow names={['sistema']} title={t.settingsPage.groups.sistema} {detail} button={tell && !tell.telling ? t.ties.tell.setUp : undefined} onclose={look}>
  {#snippet card()}<TellCard />{/snippet}
</CardRow>
