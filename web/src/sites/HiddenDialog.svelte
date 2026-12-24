<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import { kept } from './kept.svelte'
  import KeptRow from './KeptRow.svelte'
  import TextField from './TextField.svelte'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  let word = $state('')
  /** The one looked at now: each is shown only when asked for. */
  let looked = $state<string>()

  const change = (word: string, hide: boolean) => asking.run(() => kept.change(app, { type: 'setHiddenWord', word, hide }))

  async function add() {
    if (await change(word, true)) word = ''
  }
</script>

<Dialog title={t.sites.hiddenWords} submitLabel={t.sites.hide} width={420} busy={asking.busy} {onclose} onsubmit={() => void add()}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <p class="text-13 text-muted">{t.sites.hiddenNote}</p>
    <TextField label={t.sites.wordToHide} bind:value={word} maxlength={40} required />
    <ul class="flex flex-col gap-2">
      {#each kept.now?.hidden ?? [] as one, index (one)}
        <li>
          <KeptRow title={looked === one ? one : '••••'} detail={t.sites.hiddenOne(index + 1)}>
            {#snippet end()}
              <Button look="quiet" class="h-11 px-3" aria-pressed={looked === one} onclick={() => (looked = looked === one ? undefined : one)}>
                {looked === one ? t.sites.cover : t.sites.look}
              </Button>
              <Button look="quiet" class="h-11 px-3" onclick={() => void change(one, false)}>{t.sites.unhide}</Button>
            {/snippet}
          </KeptRow>
        </li>
      {/each}
    </ul>
  </div>
</Dialog>
