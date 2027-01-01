<!-- A sound, played in the message as a video is. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'

  let { file }: { file: Attachment } = $props()
</script>

<!-- Nothing of it is loaded before it is touched. -->
<audio class="w-full max-w-[500px]" controls preload="none" aria-label={t.conversing.audio(file.name)} src="/files/{file.id}"></audio>
