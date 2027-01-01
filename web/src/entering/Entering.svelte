<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { HomeStanding } from '../lib/protocol'
  import { stand } from '../lib/server'
  import Button from '../ui/Button.svelte'
  import EntryCard from './EntryCard.svelte'

  /** `expired` says this browser was in before. */
  type Props = { expired: boolean; door?: HomeStanding }
  let { expired, door }: Props = $props()

  const app = useApp()
  /** The account is entered on its site, never in a page the server serves. */
  const site = $derived(door?.site)

  const title = $derived(expired ? t.enter.expired : door?.joined ? t.places.enterTitle : t.enter.title)
  const ask = $derived.by(() => {
    if (door?.joined) return expired ? t.enter.again : t.places.enterNote
    return door && !door.here ? t.enter.elsewhere : t.enter.shortcut
  })

  /** Entered meanwhile in another tab, as by the shortcut of the program. */
  async function askAgain() {
    if ((await stand()) === 'in') app.reconnect()
  }
</script>

<svelte:window onfocus={() => void askAgain()} />

<EntryCard {title} {ask} onsubmit={() => site && location.assign(site)}>
  {#if site}
    <div class="flex flex-col gap-3">
      <Button look="strong" type="submit" class="h-12 text-15">{t.enter.button}</Button>
      <Button class="h-12 text-15" onclick={() => location.assign(`${site}sign-up`)}>{t.enter.create}</Button>
      <Button look="quiet" class="h-11 text-15" onclick={() => location.assign(`${site}forgot`)}>{t.enter.forgot}</Button>
    </div>
  {/if}
  <!-- Without the internet, the site is not there and the shortcut still is. -->
  {#if door?.joined && door.here}<p class="text-13 text-muted">{t.enter.shortcut}</p>{/if}
</EntryCard>
