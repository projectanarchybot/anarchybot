<script lang="ts">
  import { onMount } from 'svelte'
  import { Pairer } from '../anywhere/pairing.svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import Qr from '../anywhere/Qr.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import DoneMark from '../ui/DoneMark.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import type { ServerState } from './server.svelte'
  import Step from './Step.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  /** How often it is looked whether a device came in. */
  const LOOK_EVERY_MS = 2000

  const app = $derived(server.app)
  const words = $derived(t.preparing.phone)
  const pairer = new Pairer()
  const pairing = $derived(pairer.pairing)
  const drawn = $derived(pairer.drawn)
  const nowhere = $derived(pairing !== undefined && !drawn)

  /** Who was in when the step was opened: whoever comes after is new. */
  let before = $state.raw<Set<string>>()
  const newest = $derived(app.settings?.sessions.filter((session) => before && !before.has(session.id)).toSorted((a, b) => b.at - a.at)[0])

  onMount(() => {
    const look = () => app.change({ type: 'settings' }).catch(() => {})
    void look().then(() => (before = new Set(app.settings?.sessions.map((session) => session.id))))
    const timer = setInterval(() => {
      if (document.visibilityState === 'visible') void look()
    }, LOOK_EVERY_MS)
    return () => clearInterval(timer)
  })

  const onward = () => void server.go(4)
</script>

<Step
  {server}
  step={3}
  title={words.title}
  note={words.note}
  failure={pairer.asking.failure}
  next={{ label: nowhere ? t.preparing.later : undefined, run: onward }}
>
  {#if nowhere}
    <p class="text-15 text-muted">{words.nowhere}</p>
  {:else if pairing && drawn}
    <div class="flex items-center gap-8 rounded-[26px] border border-line bg-card p-6 max-mid:flex-col max-mid:gap-4 max-mid:p-4">
      {#if pairer.left > 0}
        <Qr {drawn} class="size-52 max-mid:size-44" />
        <div class="flex w-full min-w-0 flex-1 flex-col gap-4.5">
          <div class="flex flex-col gap-0.5">
            <h2 class="text-[calc(17px*var(--letters,1))] font-semibold">{words.orType}</h2>
            <p class="text-14 text-muted wrap-anywhere">{words.open(new URL(pairing.url!).host)}</p>
          </div>
          <p class="flex items-center gap-[7px] max-mid:justify-center max-mid:gap-1">
            <span class="sr-only">{pairing.code}</span>
            {#each pairing.code.split('') as digit, index (index)}
              {#if index === 3}<span class="h-[3px] w-2.5 rounded-sm bg-outline" aria-hidden="true"></span>{/if}
              <span class="flex h-16 w-13 items-center justify-center rounded-2xl bg-field text-28 font-semibold tabular-nums max-mid:h-12 max-mid:w-10 max-mid:text-22" aria-hidden="true">{digit}</span>
            {/each}
          </p>
          <p class="text-13 text-muted tabular-nums">{words.valid(stopwatch(pairer.left))}</p>
          <div role="status">
            {#if newest}
              <ul>
                <PlaceRow title={newest.name} detail={words.joined}>
                  {#snippet start()}<IconTile icon={more.smartphone} tone="violet" />{/snippet}
                  {#snippet end()}<DoneMark />{/snippet}
                </PlaceRow>
              </ul>
            {/if}
          </div>
        </div>
      {:else}
        <p class="flex-1 text-15 text-muted" role="status">{t.places.pairOver}</p>
        <Button class="h-11 px-4" onclick={() => void pairer.make()}>{t.places.pairAgain}</Button>
      {/if}
    </div>
  {:else if pairer.asking.busy}
    <Spinner label={t.settingsPage.loading} />
  {/if}
  {#snippet end()}
    {#if !nowhere}<Button look="quiet" class="h-12 px-4" onclick={onward}>{t.preparing.later}</Button>{/if}
  {/snippet}
</Step>
