<script lang="ts">
  import ServiceMark from './ServiceMark.svelte'
  import { shortOf, type Service } from './services'

  /** The top of the dialog of a service: its mark, what it is for and how it stands, with the color of that. */
  type Props = { service: Service; status: [string, string] }
  let { service, status }: Props = $props()
</script>

<div class="flex items-center gap-3.5">
  <ServiceMark {service} size={60} />
  <div class="flex min-w-0 flex-col gap-0.5">
    <span class="text-15 font-medium">{shortOf(service)}</span>
    <span class={['text-13', status[1]]} role="status">{status[0]}</span>
  </div>
</div>
