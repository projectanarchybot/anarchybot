<script lang="ts">
  import { untrack } from 'svelte'
  import ChoiceRow from '../../care/ChoiceRow.svelte'
  import { t } from '../../lib/page-texts'
  import type { ProgramState } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Dialog from '../../ui/Dialog.svelte'
  import type { GeneralSettings } from './general.svelte'

  type Props = { general: GeneralSettings; program: ProgramState; onclose: () => void }
  let { general, program, onclose }: Props = $props()

  const words = $derived(t.general.updates)
  const name = $props.id()
  // What the window opened with: what is asked again meanwhile does not move what is being picked.
  const before = untrack(() => ({ atNight: program.atNight, test: program.test }))
  let atNight = $state(before.atNight)
  let test = $state(before.test)

  async function save() {
    const same = atNight === before.atNight && test === before.test
    if (same || (await general.change({ type: 'setUpdates', atNight, test }))) onclose()
  }
</script>

{#snippet heading(id: string, text: string)}
  <h3 {id} class="mb-2 text-14 leading-5 font-semibold">{text}</h3>
{/snippet}

<Dialog title={words.title} width={420} submitLabel={t.form.save} onsubmit={() => void save()} {onclose}>
  <div class="flex flex-col gap-4">
    {#if general.asking.failure}<Alert>{general.asking.failure}</Alert>{/if}
    <div role="radiogroup" aria-labelledby="{name}-when">
      {@render heading(`${name}-when`, words.when)}
      <div class="flex flex-col gap-2">
        {#each [{ value: false, ...words.any }, { value: true, ...words.night }] as one (one.value)}
          <ChoiceRow name="{name}-hour" value={one.value} bind:picked={atNight} title={one.title} detail={one.detail} wrap class="has-checked:inset-ring-2 has-checked:inset-ring-blue" />
        {/each}
      </div>
    </div>
    <div role="radiogroup" aria-labelledby="{name}-kind">
      {@render heading(`${name}-kind`, words.kind)}
      <div class="flex flex-col gap-2">
        {#each [{ value: false, ...words.stable }, { value: true, ...words.test }] as one (one.value)}
          <ChoiceRow name="{name}-kind" value={one.value} bind:picked={test} title={one.title} detail={one.detail} wrap class="has-checked:inset-ring-2 has-checked:inset-ring-blue" />
        {/each}
      </div>
    </div>
  </div>
</Dialog>
