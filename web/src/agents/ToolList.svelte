<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Connector, Profile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { tools: Profile['tools']; connectors: Connector[] }
  let { tools = $bindable(), connectors }: Props = $props()

  const app = useApp()
  /** Files and commands are of who works with code, and only asked about with everything shown. */
  const shown = $derived(app.advanced ? own : own.filter(({ key }) => key === 'web' || key === 'browser'))
  /** Without one on the machine of the server, the line says what to install. */
  const installed = $derived(app.workspace?.browser === true)

  function use(id: string, on: boolean) {
    tools.connectors = on ? [...tools.connectors, id] : tools.connectors.filter((other) => other !== id)
  }

  const own: { key: 'files' | 'commands' | 'web' | 'browser'; icon: IconSource }[] = [
    { key: 'files', icon: more.filePen },
    { key: 'commands', icon: 'squareTerminal' },
    { key: 'web', icon: 'globe' },
    { key: 'browser', icon: 'appWindow' },
  ]
</script>

{#snippet line(icon: IconSource, name: string, help: string, get: () => boolean, set: (on: boolean) => void, disabled = false)}
  <li>
    <SwitchLine {name} {help} {get} {set} {disabled}>
      {#snippet lead()}<IconTile {icon} tone="field" />{/snippet}
    </SwitchLine>
  </li>
{/snippet}

<section class="card flex-1 gap-2.5!">
  <h3 class="text-15 font-semibold">{app.advanced ? t.form.tools : t.form.appsUsed}</h3>
  <ul class="flex flex-col gap-1">
    {#each shown as { key, icon } (key)}
      {const missing = $derived(key === 'browser' && !installed)}
      {@render line(
        icon,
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
        name,
        on ? t.connectors.one : t.connectors.off,
        () => tools.connectors.includes(id),
        (chosen) => use(id, chosen),
      )}
    {/each}
  </ul>
</section>
