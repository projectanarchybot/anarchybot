<script lang="ts">
  import { onMount } from 'svelte'
  import { extensionWords } from '../lib/words/pages/extension'
  import { LISTS } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { chooseSite, chosenSites, dropSite } from '../../../extension/learn'
  import { linked, serverOf } from '../../../extension/link'

  const words = extensionWords(window.language).learn
  const badAddress = extensionWords(window.language).link.badAddress

  let server = $state<string>()
  let sites = $state<string[]>([])
  let typed = $state('')
  let refused = $state(false)

  onMount(async () => {
    server = (await linked())?.server
    sites = await chosenSites()
  })

  async function choose(event: SubmitEvent) {
    event.preventDefault()
    // A site typed without a scheme is one of the web of today.
    const site = serverOf(typed.includes('://') ? typed : `https://${typed.trim()}`)
    refused = !site
    if (!site || !(await chooseSite(site))) return
    typed = ''
    sites = await chosenSites()
  }

  async function drop(site: string) {
    await dropSite(site)
    sites = await chosenSites()
  }
</script>

<main class="h-full overflow-y-auto p-5">
  <div class="card mx-auto max-w-140">
    <h1 class="text-18 font-semibold">{words.title}</h1>
    <p class="text-13 text-muted">{words.how}</p>
    {#if server}
      <ul class="flex flex-col gap-2">
        {#each sites as site (site)}
          <li class="flex min-h-12 items-center gap-3 rounded-[18px] bg-field py-1 pr-1.5 pl-3.5">
            <span class="min-w-0 flex-1 truncate font-semibold">{site}</span>
            <IconButton icon="x" label={words.drop(site)} size={44} onclick={() => void drop(site)} />
          </li>
        {:else}
          <li class="text-13 text-muted">{words.none}</li>
        {/each}
      </ul>
      <form class="flex flex-col gap-3.5" onsubmit={choose}>
        <Field label={words.site}>
          {#snippet children(field)}
            <input class="control h-12" autocomplete="off" spellcheck="false" required placeholder="https://exemplo.com" {...field} bind:value={typed} />
          {/snippet}
        </Field>
        {#if refused}<Alert>{badAddress}</Alert>{/if}
        <Button type="submit" look="strong" class="h-11 px-4.5">{words.choose}</Button>
      </form>
      <a class="text-13 font-medium text-blue-ink" href="{server}/{LISTS}" target="_blank" rel="noreferrer">{words.see}</a>
    {:else}
      <p class="text-13 text-muted">{words.unlinked}</p>
    {/if}
  </div>
</main>
