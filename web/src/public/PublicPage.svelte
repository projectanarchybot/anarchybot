<script lang="ts">
  import Blocks from '../live-pages/Blocks.svelte'
  import { fileSize, longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Block } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import Logo from '../ui/Logo.svelte'
  import SecretInput from '../ui/SecretInput.svelte'

  /** The copy of a page, or the files a link gives, each to be kept. */
  type Copy = { title: string } & ({ changedAt: number; blocks: Block[] } | { files: { id: string; name: string; bytes: number }[]; ticket: string })

  let copy = $state.raw<Copy>()
  let asks = $state(false)
  let password = $state('')
  let failure = $state<string>()

  const words = t.livePages.visitor

  async function open(typed?: string) {
    failure = undefined
    try {
      const answer = await fetch(location.pathname, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ password: typed }),
      })
      if (answer.ok) copy = (await answer.json()) as Copy
      else if (answer.status === 401) asks = true
      else if (answer.status === 403) failure = words.wrong
      else if (answer.status === 429) failure = words.wait(Number(answer.headers.get('retry-after')))
      else failure = answer.status === 404 ? words.gone : words.failed
    } catch {
      failure = words.failed
    }
  }

  void open()
</script>

<svelte:head><title>{copy ? `${copy.title} | anarchy` : 'anarchy'}</title></svelte:head>

<!-- What a link gives: no names, nothing of the program around it. -->
<main class="mx-auto flex h-full w-full max-w-190 flex-col gap-4 overflow-y-auto p-6 max-mid:p-4">
  {#if copy && 'files' in copy}
    <h1 class="text-28 font-semibold break-words">{copy.title}</h1>
    <ul class="flex flex-col gap-2">
      {#each copy.files as file (file.id)}
        <li class="flex items-center gap-3 rounded-2xl py-2 pr-2 pl-4 surface">
          <Icon name="paperclip" class="text-muted" />
          <span class="min-w-0 flex-1">
            <span class="block truncate font-semibold">{file.name}</span>
            <span class="block text-13 text-muted">{fileSize(file.bytes)}</span>
          </span>
          <a class="flex h-11 flex-none items-center rounded-full px-4 font-medium surface" href="{location.pathname}/{copy.ticket}/{file.id}" download={file.name}>{t.shelf.download}</a>
        </li>
      {/each}
    </ul>
  {:else if copy}
    <header>
      <h1 class="text-28 font-semibold break-words">{copy.title}</h1>
      <p class="text-muted">{words.copyOf(longDay(copy.changedAt))}</p>
    </header>
    <Blocks blocks={copy.blocks} />
  {:else}
    <div class="m-auto flex w-full max-w-80 flex-col items-center gap-4 text-center">
      <Logo />
      {#if asks}
        <form
          class="flex w-full flex-col gap-3"
          onsubmit={(event) => {
            event.preventDefault()
            void open(password)
          }}
        >
          <h1 class="text-18 font-semibold">{words.asks}</h1>
          <Field label={t.livePages.password}>
            {#snippet children(field)}<SecretInput {field} required bind:value={password} />{/snippet}
          </Field>
          <Button look="strong" class="h-12" type="submit">{words.enter}</Button>
        </form>
      {/if}
      {#if failure}<Alert>{failure}</Alert>{/if}
    </div>
  {/if}
</main>
