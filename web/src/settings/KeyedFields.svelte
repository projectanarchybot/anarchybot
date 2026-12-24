<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import type { KeyedForm, Read } from './keyed.svelte'

  let { form }: { form: KeyedForm } = $props()

  const words = $derived(t.connectors.keyed)
  const service = $derived(form.service)
  const refused = $derived(form.failure === 'refused')
  /** What the address may have to do with. */
  const atAddress = $derived(form.failure !== undefined && !refused && form.failure !== 'busy' && form.failure !== 'failing')
  const keysAt = $derived(refused || !form.looked ? service?.keysAt : undefined)
  const heading = $derived.by(() => {
    if (form.testing) return words.testingKey
    const tried = form.tried
    if (tried) return words.partly(tried.filter((one) => !one.problem).length, tried.length)
    return service ? words.may : words.whatRead
  })
  /** The reads are turned on and off: of a ready one, and of any after a part of it worked. */
  const switched = $derived(service !== undefined || form.tried !== undefined)
  /** A thing to read was asked for, so the typing goes there. */
  let writing = false

  const problemOf = (read: Read) => form.tried?.find((one) => one.name === read.name)?.problem

  function help(read: Read): string {
    const problem = problemOf(read)
    if (problem) return words.problems[problem]
    return form.tried?.some((one) => one.name === read.name) ? words.works : form.words(read)[1]
  }

  function add(): void {
    if (form.draft) form.keepDraft()
    else {
      writing = true
      form.write()
    }
  }

  function rewrite(read: Read): void {
    writing = true
    form.write(read)
  }

  function typed(change: () => void): void {
    change()
    form.changed()
  }
</script>

{#if !service}
  <Field label={t.connectors.address} error={form.wrongAddress ? words.needHttps : undefined} marked>
    {#snippet children(field)}
      <input
        class="control h-12 max-mid:text-16"
        type="url"
        autocomplete="off"
        required
        placeholder="https://"
        {...field}
        aria-invalid={field['aria-invalid'] || atAddress}
        bind:value={() => form.address, (value) => typed(() => (form.address = value))}
        {@attach (node) => (atAddress ? node.focus() : undefined)}
      />
    {/snippet}
  </Field>
{/if}

<!-- The key has the focus where it is all there is to do: a ready one just chosen, or one refused. -->
<div class="flex flex-col gap-3" {@attach (node) => (refused || service ? node.querySelector('input')?.focus() : undefined)}>
  <Field
    label={t.connectors.key}
    help={service && !form.looked && !form.connector ? words.help : undefined}
    error={refused ? words.nothing.refused(form.who) : undefined}
    marked
  >
    {#snippet children(field)}
      <SecretInput {field} required={form.needsKey} placeholder={form.needsKey ? undefined : t.keepEmpty} bind:value={() => form.key, (value) => typed(() => (form.key = value))} />
    {/snippet}
  </Field>
  {#if service && keysAt}
    <a class="surface flex h-11 items-center gap-2 self-start rounded-full px-4.5 font-medium" href={keysAt} target="_blank" rel="noopener noreferrer">
      <Icon name={more.externalLink} />{words.getKey(service.name)}
    </a>
  {/if}
</div>

{#if !refused}
  <section class="flex flex-col gap-3.5">
    <p class="font-semibold" role="status">{heading}</p>
    {#if form.testing}
      <p class="text-13 text-muted">{words.takes}</p>
    {:else if switched}
      <ul class="flex flex-col gap-1">
        {#each form.reads as read (read.name)}
          <li>
            <SwitchLine
              name={form.words(read)[0]}
              help={help(read)}
              wrong={problemOf(read) !== undefined}
              largerHelp
              get={() => read.on}
              set={(on) => {
                read.on = on
                form.noneOn = false
              }}
            />
          </li>
        {/each}
      </ul>
      {#if form.tried}<p class="text-13 text-muted">{words.asItIs}</p>{/if}
    {:else}
      {#if form.reads.length > 0}
        <ul class="flex flex-col gap-2">
          {#each form.reads as read (read.name)}
            <li class="flex min-h-15 items-center gap-3 rounded-[18px] bg-field py-1 pr-1.5 pl-3.5">
              <IconTile icon={more.fileText} tone="blue" />
              <span class="flex min-w-0 flex-1 flex-col">
                <span class="truncate font-semibold">{read.brings}</span>
                <span class="truncate text-13 text-muted">{read.path}</span>
              </span>
              <RowMenu
                label={words.moreOn(read.brings)}
                size={44}
                items={[
                  { name: words.edit, chosen: () => rewrite(read) },
                  { name: words.drop, danger: true, chosen: () => form.drop(read) },
                ]}
              />
            </li>
          {/each}
        </ul>
      {/if}
      {#if form.draft}
        <div class="flex flex-col gap-4" {@attach (node) => (writing ? node.querySelector('input')?.focus() : undefined)}>
          <Field label={words.readName} error={form.wrongDraft.brings} marked>
            {#snippet children(field)}
              <input class="control h-12 max-mid:text-16" autocomplete="off" maxlength="200" placeholder={words.readNameExample} {...field} bind:value={() => form.draft?.brings ?? '', (value) => form.draft && (form.draft.brings = value)} />
            {/snippet}
          </Field>
          <Field label={words.readPath} error={form.wrongDraft.path} marked>
            {#snippet children(field)}
              <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="300" placeholder={words.readPathExample} {...field} bind:value={() => form.draft?.path ?? '', (value) => form.draft && (form.draft.path = value)} />
            {/snippet}
          </Field>
        </div>
      {/if}
      <Button class="flex h-11 items-center gap-2 self-start px-4.5" onclick={add}><Icon name="plus" />{words.add}</Button>
    {/if}
    {#if form.noneOn}<p class="text-13 text-red-ink" role="alert">{words.needOne}</p>{/if}
  </section>

  {#if !service && !form.testing}
    <details open={form.header !== ''}>
      <summary class="flex h-11 cursor-pointer list-none items-center gap-2 font-medium [&::-webkit-details-marker]:hidden">
        <span class="flex-1">{words.more}</span>
        <Icon name="chevronDown" class="text-muted" />
      </summary>
      <Field label={words.header} help={words.headerHelp}>
        {#snippet children(field)}
          <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" {...field} bind:value={() => form.header, (value) => typed(() => (form.header = value))} />
        {/snippet}
      </Field>
    </details>
  {/if}
{/if}
