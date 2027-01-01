<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { appOf, type AppKey } from '../lib/apps'
  import { t } from '../lib/page-texts'
  import { APPS } from '../lib/route'
  import { askHelper } from '../things/ask'
  import Alert from '../ui/Alert.svelte'
  import AppIcon from '../ui/AppIcon.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'

  type Linked = { id: string; name: string; detail: string; error?: 'offline' | 'refused' | 'unreadable' }
  type Props = {
    app: AppKey
    title: string
    note: string
    linked: Linked[]
    busy: boolean
    failure?: string
    /** What to ask a bot, when the program could not find by itself what the account needs. */
    stuck?: string
    /** Where there is also another way to link: what offers it, and whether it is the one shown. */
    otherLabel?: string
    other?: boolean
    back?: string
    onlink: () => void
    onunlink: (id: string) => void
    /** What else is set of one linked, behind a button on its line. */
    onedit?: { label: string; chosen: (id: string) => void }
    onretry: () => void
    /** The fields of the form. */
    children: Snippet
  }
  let { app, title, note, linked, busy, failure, stuck, otherLabel, other = $bindable(false), back = APPS, onlink, onunlink, onedit, onretry, children }: Props = $props()

  const session = useApp()
  let unlinking = $state.raw<Linked>()
</script>

<!-- What the app is for in one sentence, and the way to link it, on a screen of its own. -->
<main class="flex min-h-0 min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex h-15 flex-none items-center gap-2 px-3 mid:px-5">
    <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />
    <h1 class="min-w-0 flex-1 text-16 font-semibold">{title}</h1>
  </header>
  <form
    class="flex min-h-0 flex-1 flex-col"
    onsubmit={(event) => {
      event.preventDefault()
      onlink()
    }}
  >
    <div class="mx-auto flex min-h-0 w-full max-w-110 flex-1 flex-col gap-4.5 overflow-y-auto px-4 pt-4">
      <AppIcon app={appOf(app)} size={64} />
      <p class="text-15 text-muted">{note}</p>
      {#if session.participates}
        {#if linked.length > 0}
          <ul class="flex flex-col gap-2" aria-label={t.linking.linked}>
            {#each linked as one (one.id)}
              <li class="flex flex-col gap-1 rounded-[20px] surface px-4 py-3">
                <div class="flex items-center gap-3">
                  <span class="flex min-w-0 flex-1 flex-col">
                    <span class="truncate font-semibold">{one.name}</span>
                    <span class="truncate text-13 text-muted">{one.detail}</span>
                  </span>
                  <Button class="h-11 px-4" aria-label={t.linking.remove(one.name)} onclick={() => (unlinking = one)}>{t.linking.unlink}</Button>
                </div>
                {#if onedit}
                  <Button look="quiet" class="h-11 self-start px-0" aria-label={`${onedit.label}: ${one.name}`} onclick={() => onedit.chosen(one.id)}>{onedit.label}</Button>
                {/if}
                {#if one.error}
                  <p class="text-13 text-orange-ink">{t.linking.errors[one.error]}</p>
                  <Button look="quiet" class="h-11 self-start px-0" onclick={onretry}>{t.linking.retry}</Button>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
        {#if failure}<Alert>{failure}</Alert>{/if}
        {#if stuck}<Button class="h-11 flex-none self-start px-4" onclick={() => askHelper(session, stuck)}>{t.linking.askBot}</Button>{/if}
        {@render children()}
      {/if}
    </div>
    {#if session.participates}
      <footer class="mx-auto flex w-full max-w-110 flex-none flex-col gap-2 px-4 pt-3 pb-7">
        <Button look="strong" class="h-13 w-full text-15" type="submit" aria-busy={busy}>{busy ? t.linking.linking : t.linking.link}</Button>
        {#if otherLabel}
          <Button look="quiet" class="h-12 w-full" onclick={() => (other = !other)}>{other ? t.linking.back : otherLabel}</Button>
        {/if}
      </footer>
    {/if}
  </form>
</main>

{#if unlinking}
  {const one = $derived(unlinking)}
  <Confirm
    icon="trash"
    title={t.linking.removeTitle(one.name)}
    text={t.linking.removeText}
    confirmLabel={t.linking.remove(one.name)}
    onconfirm={() => {
      onunlink(one.id)
      unlinking = undefined
    }}
    oncancel={() => (unlinking = undefined)}
  />
{/if}
