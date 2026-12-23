<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { AppKey } from '../lib/apps'
  import type { Item } from '../lib/protocol'
  import { APPS } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import ItemForm, { type Start } from './ItemForm.svelte'
  import type { KindName } from './kinds'

  type Props = {
    app: AppKey
    /** The button of the header, which writes a new one. */
    add: string
    onadd: () => void
    /** What the column beside says it holds, where there is room for one. */
    besideLabel: string
    beside: Snippet
    /** The form in use, if one is. */
    writing?: { kinds: KindName[]; item?: Item; start?: Start }
    onwritten: () => void
    children: Snippet
  }
  let { app: page, add, onadd, besideLabel, beside, writing, onwritten, children }: Props = $props()

  const app = useApp()
</script>

<!-- The page of an app of the person: the header with its button, a column beside and the one form. -->
{#snippet actions()}
  {#if app.participates}
    {#if narrow.current}
      <IconButton icon="plus" label={add} size={44} look="strong" onclick={onadd} />
    {:else}
      <Button look="strong" class="flex h-11 items-center gap-2 px-4.5" onclick={onadd}><Icon name="plus" size={16} />{add}</Button>
    {/if}
  {/if}
{/snippet}

<SectionPage app={page} back={narrow.current ? APPS : undefined} aside={actions} close {children} />

{#if !narrow.current}
  <aside class="flex w-80 flex-none flex-col gap-3 overflow-y-auto wide:w-104" aria-label={besideLabel}>
    {@render beside()}
  </aside>
{/if}

{#if writing}
  <ItemForm kinds={writing.kinds} item={writing.item} start={writing.start} onclose={onwritten} />
{/if}
