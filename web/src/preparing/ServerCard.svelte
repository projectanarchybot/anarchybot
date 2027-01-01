<script lang="ts">
  import { browserSaid } from '../lib/browserSaid'
  import { computerSaid } from '../lib/computer'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import GetBrowser from '../agents/GetBrowser.svelte'
  import DoneMark from '../ui/DoneMark.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'
  import ServerNameField from './ServerNameField.svelte'
  import { gigabytes, SYSTEMS, type ServerState } from './server.svelte'

  type Props = { server: ServerState }
  let { server }: Props = $props()

  const words = $derived(t.preparing.server)
  const workspace = $derived(server.app.workspace)
  const name = $derived(workspace?.serverName)
  const computer = $derived(server.computer)
  const browser = $derived(browserSaid(workspace))
  /** A name being typed, kept once the field is left. */
  let typed = $derived(workspace?.serverNamed ? (name ?? '') : '')

  const found = $derived.by(() => {
    if (!computer) return ''
    const free = computer.free === undefined ? '' : `${words.free(gigabytes(computer.free))}, `
    return words.fine(SYSTEMS[computer.system], free)
  })
</script>

{#snippet row(title: string, detail: string, missing?: IconSource)}
  <li class="flex items-center gap-3">
    {#if missing}<IconTile icon={missing} tone="orange" size={24} />{:else}<DoneMark />{/if}
    <span class="flex min-w-0 flex-col wrap-anywhere">
      <span class="leading-5 font-semibold">{title}</span>
      <span class="text-13 text-muted">{detail}</span>
    </span>
  </li>
{/snippet}

<div class="flex w-100 flex-none flex-col gap-4.5 rounded-[28px] surface p-6 max-wide:w-full max-mid:p-5">
  <div class="flex items-center gap-4">
    <Icon name={more.server} size={72} color="orange" />
    <span class="flex min-w-0 flex-col gap-0.5 wrap-anywhere">
      <span class="text-20 font-semibold">{name ?? words.unnamed}</span>
      {#if workspace?.serverNamed}<span class="text-14 text-muted">{words.chosen}</span>{/if}
    </span>
  </div>
  <form
    novalidate
    onsubmit={(event) => {
      event.preventDefault()
      server.rename(typed)
    }}
  >
    <ServerNameField bind:value={typed} computer={workspace?.serverNamed ? undefined : name} failure={server.naming.failure} onchange={() => server.rename(typed)} />
  </form>
  <ul class="flex flex-col gap-4 border-t border-line pt-4">
    {#if !computer}
      <li class="flex items-center gap-3"><Spinner size={24} />{t.settingsPage.loading}</li>
    {:else}
      {#if !computer.internet}{@render row(words.internet, words.offline, 'wifi')}{/if}
      {#if browser}
        {@render row(words.browser, browser.text, browser.missing ? 'appWindow' : undefined)}
        <GetBrowser said={browser} />
      {/if}
      {#if server.lacking}
        <li><Button class="h-11 w-full" aria-busy={server.looking.busy} onclick={() => void server.look()}>{words.again}</Button></li>
      {:else}
        {@render row(words.checked(name), found)}
      {/if}
    {/if}
    {@render row(words.chosenAlready, words.only(computerSaid(workspace).in))}
  </ul>
</div>
