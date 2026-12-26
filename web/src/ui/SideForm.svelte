<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Alert from './Alert.svelte'
  import Button from './Button.svelte'
  import Confirm from './Confirm.svelte'
  import IconButton from './IconButton.svelte'
  import type { IconSource } from './icons'
  import RowMenu from './RowMenu.svelte'
  import Unsaved from './Unsaved.svelte'

  type Props = {
    label: string
    nameLabel: string
    name: string
    maxlength?: number
    /** Where closing and going back lead. */
    list: string
    failure?: string
    busy: boolean
    dirty: boolean
    /** Holds back saving, as while something of the form was not chosen. */
    blocked?: boolean
    onsave: () => void
    /** Absent while there is nothing to run. */
    run?: { label: string; chosen: () => void }
    /** Absent while there is nothing to remove. */
    removal?: { name: string; text: string; confirmed: () => void }
    /** What else can be done with it, behind a button beside the name. */
    menu?: { name: string; icon: IconSource; chosen: () => void }[]
    /** What may be changed. */
    children: Snippet
    after: Snippet
  }
  let { label, nameLabel, name = $bindable(), maxlength, list, failure, busy, dirty, blocked = false, onsave, run, removal, menu, children, after }: Props = $props()

  const app = useApp()
  let removing = $state(false)
</script>

<!-- Beside the list it completes it; on a phone it is the whole screen. -->
<svelte:element
  this={narrow.current ? 'main' : 'aside'}
  aria-label={label}
  class="flex h-full min-w-0 flex-col max-mid:w-full mid:w-88 mid:flex-none mid:overflow-hidden mid:rounded-[24px] mid:surface wide:w-105"
>
  <form
    class="flex min-h-0 flex-1 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      onsave()
    }}
  >
    <header class="flex flex-none items-center gap-2 px-5 pt-5 pb-3 max-mid:px-3 max-mid:pt-2">
      {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={list} />{/if}
      <input
        class="min-w-0 flex-1 rounded-xl bg-transparent px-1 text-18 font-semibold placeholder:text-muted"
        aria-label={nameLabel}
        placeholder={nameLabel}
        autocomplete="off"
        {maxlength}
        required
        bind:value={name}
      />
      {#if menu?.length}<RowMenu label={t.arrange.more(label)} size={44} items={menu} />{/if}
      {#if !narrow.current}<IconButton icon="x" label={t.close} href={list} />{/if}
    </header>

    <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-5 pt-1 pb-4 max-mid:px-4">
      {#if failure}<Alert>{failure}</Alert>{/if}
      <fieldset class="contents" disabled={!app.participates}>
        {@render children()}
      </fieldset>
      {@render after()}
    </div>

    {#if app.participates}
      <footer class="flex flex-none items-center gap-2 px-5 pt-2 pb-5 max-mid:px-4 max-mid:pb-3">
        {#if run}<Button onclick={run.chosen}>{run.label}</Button>{/if}
        {#if removal}<Button look="quiet" onclick={() => (removing = true)}>{t.remove}</Button>{/if}
        <span class="flex-1"></span>
        <Button look="strong" class="h-10 px-4.5 max-mid:h-11" type="submit" aria-busy={busy} disabled={blocked}>{t.form.save}</Button>
      </footer>
    {/if}
  </form>
</svelte:element>

<Unsaved {dirty} />
{#if removing && removal}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(removal.name)}
    text={removal.text}
    confirmLabel={t.form.removeConfirm(removal.name)}
    onconfirm={() => {
      removing = false
      removal.confirmed()
    }}
    oncancel={() => (removing = false)}
  />
{/if}
