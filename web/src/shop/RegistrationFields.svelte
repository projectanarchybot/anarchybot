<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import AgentToggles from '../ui/AgentToggles.svelte'
  import Alert from '../ui/Alert.svelte'
  import Command from '../ui/Command.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import SecretInput from '../ui/SecretInput.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import type { Registering } from './registering.svelte'
  import { FIELDS, guided, SLACK_CHAT_MANIFEST, stepsOf } from './registration'

  /** The registration of a service: its steps until it is done, and then what was registered. */
  type Props = { form: Registering; name: string }
  let { form, name }: Props = $props()

  const app = useApp()
  const words = $derived(form.words)
  const page = $derived(form.provider === 'protonpass' ? app.settings?.vaultPage : undefined)
</script>

{#if !words}
  <Spinner />
{:else}
  <div class="flex flex-col gap-4">
    {#if form.asking.failure}<Alert>{form.asking.failure}</Alert>{/if}
    {#if form.vault && app.manages}
      <Segmented label={words.whose} fill options={[{ value: 'mine', label: words.mine }, { value: 'house', label: words.house }]} bind:value={form.whose} />
    {/if}
    {#if form.registered}
      {#if form.registered.shown}
        <p class="text-13 text-muted">{form.vault ? words.holds(form.registered.shown) : words.done(form.registered.shown)}</p>
      {/if}
      {#if form.vault && form.may}
        <AgentToggles label={words.bots} bind:agentIds={form.agents} />
        <p class="text-13 text-muted">{words.vaultNote}</p>
      {/if}
      {#if form.may}
        <RemoveButton class="h-10 self-start px-4.5 max-mid:h-11" label={words.forget} title={words.forgetTitle} text={words.forgetText(name)} onremove={() => form.forget()} />
      {/if}
    {:else if !form.may}
      <p class="text-muted">{words.ofHouse}</p>
    {:else if guided(form.provider)}
      <section class="flex flex-col gap-3">
        <h3 class="font-semibold">{words.steps}</h3>
        <ol class="flex list-decimal flex-col gap-3 pl-5">
          {#each stepsOf(words, form.provider) as step (step.text)}
            <li>
              <div class="flex flex-col gap-2">
                <p>{step.text}</p>
                {#if step.link}
                  <a class="flex min-h-11 items-center self-start font-medium underline" href={step.link} target="_blank" rel="noopener noreferrer">{words.open} {new URL(step.link).host}</a>
                {/if}
                {#if step.copy}
                  <Command command={SLACK_CHAT_MANIFEST} label={words.copyManifest} />
                {/if}
              </div>
            </li>
          {/each}
        </ol>
      </section>
      {#each FIELDS[form.provider] as key (key)}
        <Field label={words.fields[key]}>
          {#snippet children(field)}
            {#if key === 'clientId' || key === 'vaultName'}
              <input class="control h-12 max-mid:text-16" autocomplete="off" autocapitalize="off" spellcheck="false" required {...field} bind:value={() => form.values[key] ?? '', (value) => (form.values[key] = value)} />
            {:else}
              <SecretInput {field} required={key !== 'extraPassword'} bind:value={() => form.values[key] ?? '', (value) => (form.values[key] = value)} />
            {/if}
          {/snippet}
        </Field>
      {/each}
      {#if page}
        <p class="text-13 text-muted" role="status">{words.protonWaits}</p>
        <a class="surface flex h-11 items-center gap-2 self-start rounded-full px-4 font-medium" href={page} target="_blank" rel="noopener noreferrer">
          {words.enterProton}<Icon name={more.arrowUpRight} size={16} />
        </a>
      {:else if form.vault && form.asking.busy}
        <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{words.preparing}</p>
      {/if}
      {#if form.vault}
        <AgentToggles label={words.bots} bind:agentIds={form.agents} />
        <p class="text-13 text-muted">{words.vaultNote}</p>
      {/if}
    {/if}
  </div>
{/if}
