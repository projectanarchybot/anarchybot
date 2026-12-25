<script lang="ts">
  import EngineList from '../engines/EngineList.svelte'
  import { narrow, wide } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Spinner from '../ui/Spinner.svelte'
  import Frame from './Frame.svelte'
  import ServerCard from './ServerCard.svelte'
  import type { ServerState } from './server.svelte'

  /** The first question, with what the server is called and what was checked of it beside. */
  type Props = { server: ServerState }
  let { server }: Props = $props()

  const words = $derived(t.preparing)
  const settings = $derived(server.app.settings)
</script>

<Frame
  where={narrow.current ? words.questionShort(1) : words.question(1)}
  lit={1}
  title={words.account.title}
  note={words.account.note}
  failure={server.blocked ? words.server.needsOne : (server.moving.failure ?? server.looking.failure)}
  next={{ label: words.next, disabled: !server.connected || server.blocked, busy: server.moving.busy, run: () => void server.goOn(2) }}
  pinned
>
  {#if settings}
    <EngineList {settings} />
  {:else if server.looking.busy}
    <Spinner label={t.settingsPage.loading} />
  {/if}
  {#if !wide.current}<ServerCard {server} />{/if}
  {#snippet aside()}<ServerCard {server} />{/snippet}
</Frame>
