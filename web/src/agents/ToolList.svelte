<script lang="ts">
  import type { Connector, Profile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'
  import Switch from '../ui/Switch.svelte'

  type Props = { tools: Profile['tools']; connectors: Connector[] }
  let { tools = $bindable(), connectors }: Props = $props()

  function use(id: string, on: boolean) {
    tools.connectors = on ? [...tools.connectors, id] : tools.connectors.filter((other) => other !== id)
  }

  const own: { key: 'files' | 'commands' | 'web'; icon: IconName }[] = [
    { key: 'files', icon: 'filePen' },
    { key: 'commands', icon: 'squareTerminal' },
    { key: 'web', icon: 'globe' },
  ]
</script>

{#snippet line(icon: IconName, name: string, help: string, get: () => boolean, set: (on: boolean) => void)}
  <li>
    <!-- The whole line turns the switch, so a finger has room. -->
    <label class="flex min-h-12 cursor-pointer items-center gap-3">
      <IconTile {icon} tone="field" />
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="leading-5 font-medium">{name}</span>
        <span class="text-12 text-muted">{help}</span>
      </span>
      <Switch bind:checked={get, set} />
    </label>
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
        'plug',
        name,
        on ? t.connectors.one : t.connectors.off,
        () => tools.connectors.includes(id),
        (chosen) => use(id, chosen),
      )}
    {/each}
  </ul>
</section>
