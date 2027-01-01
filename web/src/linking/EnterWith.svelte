<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import google from '../brands/store/google.webp?url&no-inline'
  import microsoft from '../brands/sign-in/microsoft.svg?url&no-inline'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { LinkFlow } from '../shop/linking.svelte'
  import WaitingAtSite from '../shop/WaitingAtSite.svelte'
  import { s, speakShop } from '../shop/words'
  import Alert from '../ui/Alert.svelte'
  import BrandMark from '../ui/BrandMark.svelte'
  import Button from '../ui/Button.svelte'

  /** Which account to enter with, and what of the store that links. */
  type Way = { provider: 'google' | 'microsoft'; service: string }
  type Props = {
    ways: Way[]
    linked: { id: string; error?: string }[]
    /** Where this screen is, to stay on it while the person is away: what is linked first would take it off. */
    here: string
    onentered: () => void
  }
  let { ways, linked, here, onentered }: Props = $props()

  const NAMES = { google: 'Google', microsoft: 'Microsoft' }

  const app = useApp()
  const flow = new LinkFlow(app)
  onDestroy(() => flow.stop())

  $effect(() => {
    if (!app.settings) void app.change({ type: 'settings' }).catch(() => {})
  })

  const entry = $derived(app.settings?.entry)
  /** With our registration or with the one whoever runs the house made. */
  const offered = $derived(
    ways.filter(({ provider }) => entry?.providers.includes(provider) || app.settings?.registrations.some((one) => one.provider === provider)),
  )

  let chosen = $state.raw<Way>()
  /** What was linked when the person left: anything new, or a fault gone, is them coming back. */
  let before = new Map<string, string | undefined>()

  async function enter(way: Way): Promise<void> {
    chosen = way
    before = new Map(linked.map((one) => [one.id, one.error]))
    location.hash = here
    // Called while the click is handled: the browser only lets a tab open then.
    await flow.start(way.service, false, true)
    // Nothing to sign in to: the account this server already has covers it.
    if (flow.step.at === 'idle' && !flow.asking.failure) entered()
  }

  function entered(): void {
    if (!chosen) return
    chosen = undefined
    flow.stop()
    onentered()
  }

  const waiting = $derived(flow.step.at === 'waiting' ? flow.step : undefined)

  $effect(() => {
    const back = linked.some((one) => !before.has(one.id) || (before.get(one.id) !== undefined && one.error === undefined))
    if (back && untrack(() => flow.step.at) === 'waiting') entered()
  })
</script>

{#if offered.length > 0}
  {#await speakShop() then}
    <div class="flex flex-col gap-3">
      {#if flow.asking.failure}<Alert>{flow.asking.failure}</Alert>{/if}
      {#if entry?.down}<p class="text-13 text-muted" role="status">{t.linking.entryDown}</p>{/if}
      {#if waiting && chosen}
        <WaitingAtSite step={waiting} name={NAMES[chosen.provider]} onagain={() => enter(chosen!)} />
      {:else}
        {#if flow.step.at === 'slow'}<Alert>{s.slow}</Alert>{/if}
        {#each offered as way (way.service)}
          <Button class="flex h-13 w-full items-center justify-center gap-2.5 text-15" aria-busy={flow.asking.busy} onclick={() => enter(way)}>
            {#if way.provider === 'google'}
              <BrandMark src={google} size={20} />
            {:else}
              <!-- Whole, as published: its corners are part of the mark. -->
              <img class="flex-none" src={microsoft} width="20" height="20" alt="" />
            {/if}
            {t.linking.enterWith(NAMES[way.provider])}
          </Button>
        {/each}
        <p class="text-13 text-muted">{t.linking.orPassword}</p>
      {/if}
    </div>
  {/await}
{/if}
