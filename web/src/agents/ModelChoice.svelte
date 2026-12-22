<script lang="ts">
  import type { Engine, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineOptions } from '../lib/texts'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'

  /** The program and the model something runs on. */
  type Props = { workspace: Workspace; engine: Engine; model: string }
  let { workspace, engine = $bindable(), model = $bindable() }: Props = $props()
</script>

<Segmented
  label={t.form.engine}
  fill
  options={engineOptions}
  bind:value={
    () => engine,
    (chosen) => {
      engine = chosen
      // A model belongs to one program.
      model = workspace.models[chosen][0] ?? ''
    }
  }
/>
<Select aria-label={t.form.model} value={model} onchoose={(chosen) => (model = chosen)}>
  {#each new Set([...workspace.models[engine], model]) as one (one)}
    <option value={one}>{one}</option>
  {/each}
</Select>
