<script lang="ts">
  import EngineList from '../engines/EngineList.svelte'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import type { ServerState } from './server.svelte'
  import Step from './Step.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  const app = $derived(server.app)
  const words = $derived(t.preparing.account)
  const settings = $derived(app.settings)
  const connected = $derived(
    settings !== undefined && (settings.engines.some((engine) => engine.account) || settings.providers.length > 0 || !!app.workspace?.models.tools?.length),
  )
</script>

<Step {server} step={1} title={words.title} note={words.note} next={{ disabled: !connected, run: () => void server.go(2) }}>
  {#if settings}
    <EngineList {settings} />
    <p class="flex items-center gap-2.5 px-1 text-14 text-muted"><Icon name={more.lock} />{words.keptHere}</p>
  {:else if server.looking.busy}
    <Spinner label={t.settingsPage.loading} />
  {/if}
</Step>
