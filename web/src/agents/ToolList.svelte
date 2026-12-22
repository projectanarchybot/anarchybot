<script lang="ts">
  import type { Connector, Profile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { tools: Profile['tools']; connectors: Connector[] }
  let { tools = $bindable(), connectors }: Props = $props()

  function use(id: string, on: boolean) {
    tools.connectors = on ? [...tools.connectors, id] : tools.connectors.filter((other) => other !== id)
  }

  const own: { key: 'files' | 'commands' | 'web'; icon: IconSource }[] = [
    { key: 'files', icon: more.filePen },
    { key: 'commands', icon: 'squareTerminal' },
    { key: 'web', icon: 'globe' },
  ]
</script>

{#snippet line(icon: IconSource, name: string, help: string, get: () => boolean, set: (on: boolean) => void)}
  <li>
    <SwitchLine {name} {help} {get} {set}>
      {#snippet lead()}<IconTile {icon} tone="field" />{/snippet}
    </SwitchLine>
  </li>
{/snippet}

<section class="card flex-1 gap-2.5!">
  <h3 class="text-15 font-semibold">{t.form.tools}</h3>
  <ul class="flex flex-col gap-1">
    {#each own as { key, icon } (key)}
      {@render line(icon, t.form.toolNames[key], t.form.toolHelp[key], () => tools[key], (on) => (tools[key] = on))}
    {/each}
    {#each connectors as { id, name, on } (id)}
      {@render line(
        more.plug,
        name,
        on ? t.connectors.one : t.connectors.off,
        () => tools.connectors.includes(id),
        (chosen) => use(id, chosen),
      )}
    {/each}
  </ul>
</section>
