<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { modelGroups, unhidden, type ModelGroup } from '../lib/page-agents'
  import type { Engine, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineOptions } from '../lib/texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'

  /** The program and the model something runs on. */
  type Props = { workspace: Workspace; engine: Engine; model: string }
  let { workspace, engine = $bindable(), model = $bindable() }: Props = $props()

  const app = useApp()
  const tools = $derived(workspace.models.tools ?? [])
  /** Another tool is told by the id its models begin with. */
  const chosen = $derived(engine === 'acp' ? model.slice(0, model.indexOf(':')) : engine)
  const groups = $derived(
    unhidden(modelGroups(workspace), app.order.models, { engine, model }).filter(({ options }) => options[0]?.engine === engine && (engine !== 'acp' || options[0].model.startsWith(`${chosen}:`))),
  )
  const listed = $derived(groups.some(({ options }) => options.some((one) => one.model === model)))
  /** Alone, a group needs no name over it. */
  const bare = $derived(engine === 'acp')
</script>

<Segmented
  label={t.form.engine}
  fill
  options={[...engineOptions, ...tools.map(({ id, name }) => ({ value: `@${id}`, label: name }))]}
  bind:value={
    () => chosen,
    (value) => {
      engine = value === 'claude' || value === 'codex' ? value : 'acp'
      // A model belongs to one program.
      model = value === 'claude' || value === 'codex' ? (workspace.models[value][0] ?? '') : `${value}:`
    }
  }
>
  {#snippet lead(one)}
    <!-- With more than three there is only room for the names. -->
    {#if tools.length < 2}<BrandMark src={markOf(one.replace('@', ''))} size={18} />{/if}
  {/snippet}
</Segmented>
<Select aria-label={t.form.model} value={model} onchoose={(value) => (model = value)}>
  {#if !listed}<option value={model}>{model}</option>{/if}
  {#each groups as group (group.name)}
    {#if group.own}
      {@render listedOf(group.options.filter((one) => !one.older))}
      {#if group.options.some((one) => one.older)}
        <optgroup label={t.inside.otherModels}>{@render listedOf(group.options.filter((one) => one.older))}</optgroup>
      {/if}
    {:else if bare}
      {@render listedOf(group.options)}
    {:else}
      <optgroup label={group.name}>{@render listedOf(group.options)}</optgroup>
    {/if}
  {/each}
</Select>

{#snippet listedOf(options: ModelGroup['options'])}
  {#each options as one (one.model)}
    <option value={one.model}>{one.label}</option>
  {/each}
{/snippet}
