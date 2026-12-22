<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Connector, Profile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import type { AgentColor } from '../lib/protocol'
  import AppIcon from '../ui/AppIcon.svelte'
  import type { IconSource } from '../ui/icons'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { tools: Profile['tools']; connectors: Connector[] }
  let { tools = $bindable(), connectors }: Props = $props()

  const app = useApp()
  const own: { key: 'files' | 'commands' | 'web' | 'browser'; icon: IconSource; color: AgentColor }[] = [
    { key: 'files', icon: more.filePen, color: 'yellow' },
    { key: 'commands', icon: 'squareTerminal', color: 'orange' },
    { key: 'web', icon: 'globe', color: 'blue' },
    { key: 'browser', icon: 'appWindow', color: 'violet' },
  ]
  /** Files and commands are of who works with code, and only asked about with everything shown. */
  const shown = $derived(app.advanced ? own : own.filter(({ key }) => key === 'web' || key === 'browser'))
  /** Without one on the machine of the server, the line says what to install. */
  const installed = $derived(app.workspace?.browser === true)

  function use(id: string, on: boolean) {
    tools.connectors = on ? [...tools.connectors, id] : tools.connectors.filter((other) => other !== id)
  }
</script>

{#snippet line(icon: IconSource, color: AgentColor, name: string, help: string, get: () => boolean, set: (on: boolean) => void, disabled = false)}
  <li>
    <SwitchLine {name} {help} {get} {set} {disabled} roomy>
      {#snippet lead()}<AppIcon app={{ icon, color }} size={40} />{/snippet}
    </SwitchLine>
  </li>
{/snippet}

<section class="card flex-none gap-2.5! rounded-3xl!">
  <h3 class="text-16 font-semibold">{app.advanced ? t.form.tools : t.form.appsUsed}</h3>
  <ul class="flex flex-col">
    {#each shown as { key, icon, color } (key)}
      {const missing = $derived(key === 'browser' && !installed)}
      {@render line(
        icon,
        color,
        t.form.toolNames[key],
        missing ? t.form.noBrowser : t.form.toolHelp[key],
        () => tools[key] && !missing,
        (on) => (tools[key] = on),
        missing,
      )}
    {/each}
    <!-- What is connected is set up with everything shown. A bot keeps what it was given either way. -->
    {#each app.advanced ? connectors : [] as { id, name, on } (id)}
      {@render line(
        'plug',
        'green',
        name,
        on ? t.connectors.one : t.connectors.off,
        () => tools.connectors.includes(id),
        (chosen) => use(id, chosen),
      )}
    {/each}
  </ul>
</section>
