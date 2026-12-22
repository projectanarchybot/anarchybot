<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { COLORS, nameProblem, newProfile, SHAPES, type NameProblem } from '../lib/agents'
  import { Asking } from '../lib/asking.svelte'
  import type { Engine, Workspace } from '../lib/protocol'
  import { NEW_CONVERSATION, newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import AssembleButton from '../team/AssembleButton.svelte'
  import { engineOptions } from '../lib/texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'

  /** `connected` is the program that already has an account, if any. */
  type Props = { workspace: Workspace; connected: Engine | undefined }
  let { workspace, connected }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const group = $props.id()

  /** Each one a shape and a colour, so that one press gives the whole look. */
  const looks = COLORS.map((color, index) => ({ shape: SHAPES[index]!, color }))

  let look = $state(0)
  let name = $state('')
  let picked = $state<Engine>()
  let nameError = $state<NameProblem>()
  const engine = $derived(picked ?? connected ?? 'claude')

  async function create() {
    nameError = nameProblem(name.trim(), workspace.agents, '')
    if (nameError || !workspace.project || !connected) return
    const profile = { ...newProfile(workspace, name.trim()), ...looks[look]!, engine, model: workspace.models[engine][0] ?? '' }
    // This screen leaves as soon as the agent exists.
    const talked = workspace.conversations.length > 0
    if (!(await asking.run(() => app.ask({ type: 'createAgent', agentId: newId(), profile })))) return
    // With nothing said yet in the project, home is already where the first request is written.
    if (talked) location.hash = NEW_CONVERSATION
  }
</script>

<form
  class="flex flex-1 flex-col gap-4.5"
  novalidate
  onsubmit={(event) => {
    event.preventDefault()
    void create()
  }}
>
  <fieldset class="flex gap-2 max-mid:gap-1.5">
    <legend class="sr-only">{t.form.shape}</legend>
    {#each looks as one, index (one.shape)}
      <label class="look">
        <input
          type="radio"
          class="absolute inset-0 z-10 cursor-pointer appearance-none rounded-[22px]"
          name={group}
          value={index}
          aria-label="{t.form.shapes[one.shape]}, {t.form.colors[one.color]}"
          bind:group={look}
        />
        <AgentBadge agent={one} size={52} />
      </label>
    {/each}
  </fieldset>
  <Field label={t.form.name} error={nameError && t.form.nameProblem[nameError]}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocomplete="off" placeholder="Nina" {...field} bind:value={name} oninput={() => (nameError = undefined)} />
    {/snippet}
  </Field>
  <div class="flex flex-col gap-2">
    <span class="font-medium">{t.form.model}</span>
    <Segmented
      label={t.form.engine}
      fill
      options={engineOptions}
      bind:value={() => engine, (chosen) => (picked = chosen)}
    />
  </div>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <span class="flex-1"></span>
  <Button look="strong" type="submit" class="h-13 w-full text-16" disabled={!workspace.project || !connected} aria-busy={asking.busy}>
    {t.first.create}
  </Button>
  <AssembleButton class="h-13 w-full" disabled={!workspace.project || !connected} />
</form>

<style>
  .look {
    position: relative;
    display: flex;
    padding: 5px;
    border: 2px solid transparent;
    border-radius: 22px;
  }

  .look:has(:checked) {
    border-color: var(--blue);
  }

  .look:has(:focus-visible) {
    outline: 2px solid var(--blue);
    outline-offset: 2px;
  }
</style>
