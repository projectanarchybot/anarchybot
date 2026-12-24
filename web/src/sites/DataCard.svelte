<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import CardDialog from './CardDialog.svelte'
  import DetailsDialog from './DetailsDialog.svelte'
  import HiddenDialog from './HiddenDialog.svelte'
  import { kept } from './kept.svelte'
  import KeptRow from './KeptRow.svelte'

  let { wanted }: { wanted: boolean } = $props()

  const app = useApp()
  const asking = new Asking()
  void asking.run(() => kept.change(app, { type: 'keptForPages' }))
  const details = $derived(kept.now?.details)
  const card = $derived(kept.now?.card)

  let editing = $state.raw<'contact' | 'address' | 'card' | 'hidden'>()

  const rows = $derived([
    { part: 'contact', icon: more.user, title: t.sites.contact, detail: t.sites.forForms },
    { part: 'address', icon: more.mapPin, title: t.sites.address, detail: details?.street || t.sites.forForms },
    { part: 'card', icon: 'wallet', title: card ? t.sites.cardEnding(card.tail) : t.sites.card, detail: t.sites.onlyYes },
    { part: 'hidden', icon: more.eye, title: t.sites.hiddenWords, detail: t.sites.hiddenCount(kept.now?.hidden.length ?? 0) },
  ] as const)
</script>

<SettingsCard group="dados" {wanted}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#each rows as row (row.part)}
      <li>
        <!-- Nothing opens before what there is has come: saving would write over it. -->
        <KeptRow icon={row.icon} tone="green" title={row.title} detail={row.detail} onopen={() => kept.now && (editing = row.part)}>
          {#snippet end()}<Icon name={more.chevronRight} class="text-muted" />{/snippet}
        </KeptRow>
      </li>
    {/each}
  </ul>
  <p class="text-13 leading-[19px] text-muted">{t.sites.firstTime}</p>
</SettingsCard>

{#if editing === 'card'}
  <CardDialog onclose={() => (editing = undefined)} />
{:else if editing === 'hidden'}
  <HiddenDialog onclose={() => (editing = undefined)} />
{:else if editing && details}
  <DetailsDialog part={editing} {details} onclose={() => (editing = undefined)} />
{/if}
