<script lang="ts">
  import { browserSaid } from '../lib/browserSaid'
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { Connector, Profile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import type { AgentColor } from '../lib/protocol'
  import AppIcon from '../ui/AppIcon.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import GetBrowser from './GetBrowser.svelte'
  import { markAt } from '../ui/brands'
  import type { IconSource } from '../ui/icons'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { tools: Profile['tools']; connectors: Connector[] }
  let { tools = $bindable(), connectors }: Props = $props()

  const app = useApp()
  type Own = 'mail' | 'calendar' | 'files' | 'commands' | 'web' | 'browser'
  const own: { key: Own; icon: IconSource; color: AgentColor | 'red' }[] = [
    { key: 'mail', icon: 'mail', color: 'blue' },
    { key: 'calendar', icon: 'calendar', color: 'red' },
    { key: 'files', icon: more.filePen, color: 'yellow' },
    { key: 'commands', icon: 'squareTerminal', color: 'orange' },
    { key: 'web', icon: 'globe', color: 'blue' },
    { key: 'browser', icon: 'appWindow', color: 'violet' },
  ]
  /** Files and commands are of who works with code, and only asked about with everything shown. */
  const shown = $derived(app.advanced ? own : own.filter(({ key }) => key !== 'files' && key !== 'commands'))
  /** Where the browser is not there to be used, the line says how it stands. */
  const browser = $derived(browserSaid(app.workspace))
  const installed = $derived(app.workspace?.browser === true)

  function use(id: string, on: boolean) {
    tools.connectors = on ? [...tools.connectors, id] : tools.connectors.filter((other) => other !== id)
  }
</script>

{#snippet line(lead: Snippet, name: string, help: string, get: () => boolean, set: (on: boolean) => void, disabled = false)}
  <li>
    <SwitchLine {name} {help} {get} {set} {disabled} {lead} roomy>
    </SwitchLine>
  </li>
{/snippet}

<section class="card flex-none gap-2.5! rounded-3xl!">
  <h3 class="text-16 font-semibold">{app.advanced ? t.form.tools : t.form.appsUsed}</h3>
  <ul class="flex flex-col">
    {#each shown as { key, icon, color } (key)}
      {const missing = $derived(key === 'browser' && !installed)}
      {#snippet lead()}<AppIcon app={{ icon, color }} size={40} />{/snippet}
      {@render line(
        lead,
        t.form.toolNames[key],
        (key === 'browser' ? browser?.text : undefined) ?? t.form.toolHelp[key],
        () => (tools[key] ?? false) && !missing,
        (on) => (tools[key] = on),
        missing,
      )}
      {#if key === 'browser' && browser}<GetBrowser said={browser} />{/if}
    {/each}
    <!-- What is connected is set up with everything shown. A bot keeps what it was given either way. -->
    {#each app.advanced ? connectors : [] as { id, name, address, on } (id)}
      {#snippet lead()}<BrandMark src={markAt(address)} other={{ icon: 'plug', tone: 'green' }} size={40} />{/snippet}
      {@render line(
        lead,
        name,
        on ? t.connectors.one : t.connectors.off,
        () => tools.connectors.includes(id),
        (chosen) => use(id, chosen),
      )}
    {/each}
  </ul>
</section>
