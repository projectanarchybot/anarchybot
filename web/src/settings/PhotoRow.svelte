<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import type { PhotoChoice } from './photoChoice.svelte'

  /** The picture in a window, with the ways to put another or take it away. */
  type Props = { choice: PhotoChoice; /** Where the one kept is. */ kept: string | undefined; preview: Snippet<[string | undefined]> }
  let { choice, kept, preview }: Props = $props()

  let picker = $state<HTMLInputElement>()
  const shown = $derived(choice.shown(kept))
</script>

<div class="flex flex-none flex-col items-center gap-3">
  {@render preview(shown)}
  <div class="flex gap-2">
    <Button class="flex h-11 items-center gap-2 px-4" onclick={() => picker?.click()} {@attach (button: HTMLElement) => void (choice.back && button.focus())}>
      {#if !shown}<Icon name={more.camera} size={18} />{/if}
      {shown ? t.youCard.changePhoto : t.youCard.putPhoto}
    </Button>
    {#if shown}
      <Button look="quiet" class="h-11 px-4" onclick={() => choice.drop(kept !== undefined)}>{t.youCard.dropPhoto}</Button>
    {/if}
  </div>
  <input class="hidden" type="file" accept="image/jpeg,image/png,image/webp" aria-label={t.youCard.putPhoto} bind:this={picker} onchange={(event) => void choice.take(event.currentTarget)} />
</div>
{#if choice.unreadable}<Alert>{t.youCard.photoFailed}</Alert>{/if}
