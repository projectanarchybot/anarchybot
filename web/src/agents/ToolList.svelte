<script lang="ts">
  import type { Profile } from '../lib/protocol'
  import { t } from '../lib/texts'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconName } from '../ui/icons'
  import Switch from '../ui/Switch.svelte'

  type Props = { tools: Profile['tools'] }
  let { tools = $bindable() }: Props = $props()

  const own: { key: 'files' | 'commands' | 'web'; icon: IconName }[] = [
    { key: 'files', icon: 'filePen' },
    { key: 'commands', icon: 'squareTerminal' },
    { key: 'web', icon: 'globe' },
  ]
</script>

<section class="card flex-1 gap-2.5!">
  <h3 class="text-15 font-semibold">{t.form.tools}</h3>
  <ul class="flex flex-col gap-1">
    {#each own as { key, icon } (key)}
      <li>
        <!-- The whole line turns the switch, so a finger has room. -->
        <label class="flex min-h-12 cursor-pointer items-center gap-3">
          <IconTile {icon} tone="field" />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="leading-5 font-medium">{t.form.toolNames[key]}</span>
            <span class="text-12 text-muted">{t.form.toolHelp[key]}</span>
          </span>
          <Switch bind:checked={tools[key]} />
        </label>
      </li>
    {/each}
  </ul>
</section>
