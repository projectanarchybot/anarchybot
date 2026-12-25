<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import type { ServiceOffer } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import ServiceDialog from './ServiceDialog.svelte'
  import ServiceMark from './ServiceMark.svelte'
  import { linkOf, servicesOf, shortOf, type Service } from './services'
  import { s } from './words'

  /** A service a bot offers under its answer: linked through the same dialog as in the store. */
  type Props = { conversation: ConversationView; offer: ServiceOffer }
  let { conversation, offer }: Props = $props()

  const app = useApp()
  const service = $derived(servicesOf(app.settings?.store).find((one) => one.key === offer.service))
  let linking = $state.raw<Service>()

  const answer = (link: boolean) => app.ask({ type: 'answerServiceOffer', conversationId: conversation.id, messageId: offer.messageId, link })

  function begin(): void {
    // A refusal is already logged by the connection.
    void answer(true).catch(() => {})
    // What is linked is asked for, so that the dialog opens as it stands.
    void app.change({ type: 'settings' }).catch(() => {})
    linking = service
  }
</script>

{#if service}
  <section class="flex max-w-105 flex-col gap-2" aria-label={s.offered(service.name)}>
    <div class="flex flex-col gap-3.5 rounded-[22px] border border-line bg-card p-4">
      <div class="flex items-center gap-3">
        <ServiceMark {service} />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate font-semibold">{service.name}</span>
          <span class="text-13 text-muted">{shortOf(service)}</span>
        </span>
      </div>
      <div class="flex items-center justify-between gap-2">
        <Button look="quiet" class="h-11 px-3" onclick={() => void answer(false).catch(() => {})}>{s.notNow}</Button>
        <Button look="strong" class="h-11 px-5" aria-label={s.offered(service.name)} onclick={begin}>{s.link}</Button>
      </div>
    </div>
    <p class="flex items-start gap-2 text-13 text-muted">
      <Icon name="shield" size={17} class="text-green-ink" />
      <span class="min-w-0 flex-1">{s.goesOn}</span>
    </p>
  </section>
  {#if linking && app.workspace}
    <ServiceDialog
      service={linking}
      connector={linkOf(linking, app.settings?.connectors ?? [])}
      workspace={app.workspace}
      onopen={(next) => (linking = next)}
      onclose={() => (linking = undefined)}
    />
  {/if}
{/if}
