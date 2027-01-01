<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { timeOfDay } from '../lib/format'
  import { minutesUntil, workTime } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import { remembered } from '../lib/storage'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'

  /** The program about to start again, while it is out, and once it is back. */
  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.care.restart)
  const titleId = $props.id()

  /** How long it usually is out, in milliseconds. */
  const OUT_FOR = 60_000
  const NOTICE = 'wasOut'

  const coming = $derived(app.workspace?.restarting)
  const wasOut = $derived(app.workspace?.wasOut)
  const offline = $derived(app.link.state === 'offline')

  /** The window that was closed, and the notice that was read. */
  let closed = $state<number>()
  let read = $state(Number(remembered.read(NOTICE)))

  function gotIt(at: number) {
    read = at
    remembered.write(NOTICE, String(at))
  }
</script>

{#if coming && offline}
  {#if closed !== coming.at}
    {const at = $derived(coming.at)}
    <Modal labelledby={titleId} width={420} onclose={() => (closed = at)}>
      <div class="flex flex-col items-center gap-3 p-6 text-center">
        <Icon name={more.server} size={56} color="orange" />
        <h2 class="text-20 leading-[27px] font-semibold" id={titleId}>{coming.update ? words.updating : words.restarting}</h2>
        <p class="leading-[21px] text-muted">{words.usually}</p>
        <Button class="h-11 px-4" onclick={() => app.reconnect()}>{words.tryNow}</Button>
      </div>
    </Modal>
  {/if}
{:else if coming}
  <!-- One that starts right away is not warned about: it is only said so that its window can be. -->
  {#if coming.at - now() > 2000}
    <div role="status">
      <Pill title={words.back(timeOfDay(coming.at + OUT_FOR))} detail={(coming.update ? words.updateIn : words.restartIn)(minutesUntil(coming.at, now()))}>
        {#snippet lead()}<Icon name={more.refresh} size={36} color="blue" />{/snippet}
        {#snippet end()}
          <Button look="outlineDark" class="h-11 px-4" aria-busy={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'postponeRestart' }))}>
            {words.notNow}
          </Button>
        {/snippet}
      </Pill>
    </div>
  {/if}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{:else if wasOut && wasOut.at !== read}
  {const at = $derived(wasOut.at)}
  <div role="status">
    <Pill title={wasOut.why ? t.care.happened.out[wasOut.why] : words.wasUpdated} detail={words.outFor(workTime(wasOut.at - wasOut.from))}>
      {#snippet lead()}<Icon name={more.server} size={36} color="orange" />{/snippet}
      {#snippet end()}
        <Button look="outlineDark" class="h-11 px-4" onclick={() => gotIt(at)}>{words.gotIt}</Button>
      {/snippet}
    </Pill>
  </div>
{/if}
