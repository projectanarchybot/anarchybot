<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { onMount } from 'svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { CheckKind, Checkup } from '../lib/protocol'
  import { settingsHref, type SettingsGroup } from '../lib/route'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'
  import ServerFacts from './ServerFacts.svelte'

  /** What only the person can put right, and the screen where. */
  const PUT_RIGHT_AT: Partial<Record<CheckKind, SettingsGroup>> = { claude: 'modelos', codex: 'modelos', signIn: 'modelos', apps: 'conectores' }

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  let found = $state.raw<Checkup>()
  /** What the person is about to agree to. */
  let shown = $state<CheckKind>()

  const check = () => asking.run(async () => (found = await app.ask({ type: 'checkup' })))
  onMount(() => void check())

  function repair(kind: CheckKind) {
    shown = undefined
    const where = PUT_RIGHT_AT[kind]
    if (where) location.hash = settingsHref(where)
    else void asking.run(async () => (found = await app.ask({ type: 'repair', check: kind })))
  }
</script>

<SettingsCard group="certo">
  {#snippet action()}
    <Button class="h-11 px-4" aria-busy={asking.busy} onclick={() => void check()}>{t.care.checkup.check}</Button>
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !found}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else}
    <ul class="flex flex-col gap-3" aria-live="polite">
      {#if found.ok > 0}
        <li class="flex min-h-12 items-center gap-2.5 rounded-[18px] bg-field px-3.5">
          <Icon name="check" size={20} class="flex-none text-green-ink" />
          <span class="font-semibold">{t.care.checkup.fine(found.ok)}</span>
        </li>
      {/if}
      {#each found.problems as problem (problem.kind)}
        {const words = $derived(t.care.checkup.problems[problem.kind])}
        <PlaceRow title={words.title(problem.days, problem.name ?? '')} detail={'detail' in words ? words.detail : words.detailOf(computer.this)}>
          {#snippet start()}<Icon name={more.triangleAlert} size={20} class="flex-none text-orange-ink" />{/snippet}
          {#snippet end()}
            <Button class="h-11 px-4" onclick={() => (shown = problem.kind)}>{t.care.checkup.repair}</Button>
          {/snippet}
        </PlaceRow>
      {/each}
    </ul>
    <p class="text-13 text-muted">{t.care.checkup.note}</p>
    {#if found.server}<ServerFacts server={found.server} onchange={(next) => (found = next)} oncheck={check} />{/if}
  {/if}
</SettingsCard>

{#if shown}
  {const kind = $derived(shown)}
  <Window title={t.care.checkup.repair} onclose={() => (shown = undefined)} onsubmit={() => repair(kind)}>
    <p>{t.care.checkup.problems[kind].fix}</p>
    {#snippet actions()}
      <Button look="quiet" onclick={() => (shown = undefined)}>{t.cancel}</Button>
      <Button look="strong" type="submit">{PUT_RIGHT_AT[kind] ? t.care.checkup.open : t.care.checkup.repair}</Button>
    {/snippet}
  </Window>
{/if}
