<script lang="ts">
  import { onMount } from 'svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { list } from '../lib/format'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AppKey } from '../lib/protocol'
  import SettingsCard from '../settings/SettingsCard.svelte'
  import Alert from '../ui/Alert.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import AppKeyDialog from './AppKeyDialog.svelte'
  import AsksWindow from './AsksWindow.svelte'

  const app = useApp()
  const asking = new Asking()
  let keys = $state.raw<AppKey[]>()
  let giving = $state(false)
  let seeing = $state.raw<AppKey>()
  let removing = $state.raw<AppKey>()

  const read = async () => ({ keys } = await app.ask({ type: 'appKeys' }))
  onMount(() => void asking.run(read))

  function detail({ bots, until }: AppKey): string {
    const names = list(bots.map((id) => app.agent(id).name))
    const end = until === undefined ? t.care.apps.endless : until < now() ? t.care.apps.ended(longDay(until)) : t.care.apps.until(longDay(until))
    return `${t.care.apps.only(names)}, ${end}`
  }

  // The kind of a program is not asked: one named a server is drawn as one.
  const iconOf = ({ name }: AppKey) => (/servidor|server/i.test(name) ? more.server : more.monitor)

  function remove(key: AppKey) {
    removing = undefined
    void asking.inTurn(key.id, async () => ({ keys } = await app.ask({ type: 'removeAppKey', id: key.id })))
  }

  function askToRemove(key: AppKey) {
    seeing = undefined
    removing = key
  }
</script>

<SettingsCard group="outrosApps">
  {#snippet action()}
    <IconButton icon="plus" label={t.care.apps.give} look="field" size={narrow.current ? 44 : 36} iconSize={16} onclick={() => (giving = true)} />
  {/snippet}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !keys}
    {#if asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {:else if keys.length > 0}
    <ul class="flex flex-col gap-3">
      {#each keys as key (key.id)}
        <PlaceRow title={key.name} detail={detail(key)} onopen={() => (seeing = key)}>
          {#snippet start()}<IconTile icon={iconOf(key)} tone="violet" />{/snippet}
          {#snippet end()}
            <RowMenu
              label={t.care.apps.more}
              size={44}
              items={[
                { name: t.care.apps.asked, chosen: () => (seeing = key) },
                { name: t.care.apps.remove, danger: true, chosen: () => askToRemove(key) },
              ]}
            />
          {/snippet}
        </PlaceRow>
      {/each}
    </ul>
    <p class="text-13 text-muted">{t.care.apps.note}</p>
  {:else}
    <p class="text-13 text-muted">{t.care.apps.none}</p>
  {/if}
</SettingsCard>

{#if giving}
  <AppKeyDialog
    onclose={() => {
      giving = false
      void asking.inTurn('given', read)
    }}
  />
{/if}
{#if seeing}
  {const shown = $derived(seeing)}
  <AsksWindow key={shown} onremove={() => askToRemove(shown)} onclose={() => (seeing = undefined)} />
{/if}
{#if removing}
  {const key = $derived(removing)}
  <Confirm
    icon="trash"
    title={t.care.apps.removeTitle(key.name)}
    text={t.care.apps.removeText}
    confirmLabel={t.care.apps.remove}
    onconfirm={() => remove(key)}
    oncancel={() => (removing = undefined)}
  />
{/if}
