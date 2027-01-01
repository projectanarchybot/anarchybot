<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { FixFound, Fixing } from '../lib/protocol'
  import { settingsHref } from '../lib/route'
  import ItemRow from '../settings/ItemRow.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'
  import { useLooked } from './looked.svelte'

  /** How often it is asked how far the looking is, in milliseconds. */
  const EVERY = 700

  type Props = { onclose: () => void; onrestore: () => void }
  let { onclose, onrestore }: Props = $props()

  const app = useApp()
  const looked = useLooked()
  const asking = new Asking()
  let fixing = $state.raw<Fixing>()
  const words = $derived(t.care.fixing)

  async function told(type: 'fix' | 'fixing') {
    fixing = await app.ask({ type })
    // The card says how the server is after it. A refusal is already logged by the connection.
    if (!fixing.running) void Promise.all([looked.check(), looked.measure()]).catch(() => {})
  }

  const start = () => asking.run(() => told('fix'))
  onMount(() => void start())

  $effect(() => {
    if (!fixing?.running) return
    const again = setTimeout(() => void asking.run(() => told('fixing')), EVERY)
    return () => clearTimeout(again)
  })

  /** Does something that may put it right, and looks again. */
  const solve = (work: () => Promise<unknown>) =>
    asking.run(async () => {
      await work()
      await told('fix')
    })

  const isTool = (part: FixFound['part']) => part === 'claude' || part === 'codex'

  function title(found: FixFound): string {
    const signedOut = found.state === 'needs' && found.why === 'signedOut'
    return signedOut && (found.part === 'claude' || found.part === 'codex') ? words.account[found.part] : words.parts[found.part]
  }

  function detail(found: FixFound): string {
    if (found.state === 'needs') return words.why[found.why]
    if (found.state === 'fine') return words.fine
    return isTool(found.part) ? words.installedAgain : words.fixed
  }

  /** The button that solves what only the person gives. */
  function way(found: FixFound): { label: string; act: () => void } | undefined {
    if (found.state !== 'needs') return
    if (found.why === 'signedOut' || (found.why === 'notThere' && isTool(found.part))) {
      return { label: words.enter, act: () => (location.hash = settingsHref('modelos')) }
    }
    if (found.why === 'full') return { label: t.care.server.clean, act: () => void solve(() => looked.free({ type: 'cleanSpace' })) }
    if (found.why === 'damaged') return { label: t.copies.door, act: onrestore }
    if (found.why === 'notCopied') return { label: t.care.server.copyNow, act: () => void solve(() => app.change({ type: 'backUp' })) }
  }
</script>

<Window title={words.title} {onclose}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <ul class="flex flex-col gap-4" aria-live="polite">
    {#each fixing?.found ?? [] as found (found.part)}
      {const action = $derived(way(found))}
      <ItemRow strong wholeTitle wrap title={title(found)} detail={detail(found)}>
        {#snippet start()}
          {#if found.state === 'needs'}
            <Icon name={more.triangleAlert} size={24} color="orange" />
          {:else}
            <span class="flex size-6 flex-none items-center justify-center rounded-full bg-green text-white">
              <Icon name="check" size={14} />
            </span>
          {/if}
        {/snippet}
        {#snippet end()}
          {#if action}<Button class="h-11 px-4" aria-busy={asking.busy} onclick={action.act}>{action.label}</Button>{/if}
        {/snippet}
      </ItemRow>
    {/each}
    {#if fixing?.running && fixing.now}
      <li class="flex min-h-12 items-center gap-2.5 text-13 text-muted">
        <Spinner />
        {words.looking(words.parts[fixing.now])}
      </li>
    {/if}
  </ul>
  {#if !fixing && asking.busy}<Spinner label={t.settingsPage.loading} />{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
    <!-- One asked while the line fell is asked no more: it can be asked again. -->
    {#if !fixing?.running || asking.failure}
      <Button aria-busy={asking.busy} onclick={() => void start()}>{words.again}</Button>
    {/if}
  {/snippet}
</Window>
