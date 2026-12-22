<script lang="ts">
  import type { Engine, ProviderModels, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineOptions } from '../lib/texts'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'

  /** The program and the model something runs on. */
  type Props = { workspace: Workspace; engine: Engine; model: string }
  let { workspace, engine = $bindable(), model = $bindable() }: Props = $props()

  /** The models of the services run through Codex. */
  const services = $derived(engine === 'codex' ? (workspace.models.providers ?? []) : [])
  const listed = $derived(services.flatMap((service) => service.models.map((one) => serviceModel(service, one))))

  /** How a model of a service is told apart from those of the tool. */
  function serviceModel({ id }: ProviderModels, one: string): string {
    return `@${id}:${one}`
  }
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
  {#each new Set([...workspace.models[engine], ...(listed.includes(model) ? [] : [model])]) as one (one)}
    <option value={one}>{one}</option>
  {/each}
  {#each services as service (service.id)}
    <optgroup label={service.name}>
      {#each service.models as one (one)}
        <option value={serviceModel(service, one)}>{one}</option>
      {/each}
    </optgroup>
  {/each}
</Select>
