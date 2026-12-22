<script lang="ts">
  /** `solid` where it has to be seen at a glance, as on a contact or an app. */
  type Props = { value: number; solid?: boolean; class?: string }
  let { value, solid = false, class: extra }: Props = $props()
</script>

<!-- How many are waiting for the person. -->
<span
  class={[
    'flex h-5.5 min-w-5.5 flex-none items-center justify-center rounded-full px-1.5 text-12',
    solid ? 'bg-orange font-bold text-[#101214]' : 'bg-orange-soft font-semibold text-orange-ink',
    extra,
  ]}
>
  {value}
</span>
