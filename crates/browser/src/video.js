// Run where no script of the page changes what it sees, in the bot's browser and in a tab the
// person gave. Reads the words of the video of a document from its captions, or else reads the
// sound of its file, a piece at a time, without ever playing it: nothing here tells the site that
// anybody watched.
async function (spec) {
  const RATE = 16000
  const MOST_SECONDS = 3600
  const MOST_BYTES = 150 * 1024 * 1024
  const MOST_CHARS = 500000
  const LOOKS_BACK = 3 * RATE
  const QUIET = RATE / 10
  // The sound is let go when nobody asks for a piece of it for this long.
  const KEPT_MS = 6 * 60 * 1000
  const sleep = (ms) => new Promise((done) => setTimeout(done, ms))

  const keep = (sound) => {
    globalThis.anarchySound = sound
    clearTimeout(sound.timer)
    sound.timer = setTimeout(() => delete globalThis.anarchySound, KEPT_MS)
  }

  const look = () => {
    const videos = []
    let framed = false
    const waiting = [document]
    while (waiting.length > 0) {
      for (const element of waiting.pop().querySelectorAll('*')) {
        if (element.tagName === 'VIDEO') videos.push(element)
        if (element.shadowRoot) waiting.push(element.shadowRoot)
        if (element.tagName !== 'IFRAME') continue
        if (element.contentDocument) waiting.push(element.contentDocument)
        else framed ||= element.allowFullscreen
      }
    }
    return { videos, framed }
  }

  const tracksOf = (video) => [...video.textTracks].filter((track) => track.kind === 'captions' || track.kind === 'subtitles')

  const captions = async (video) => {
    const rank = (track) => (track.language.toLowerCase().startsWith(spec.language) ? 0 : 1)
    for (const track of tracksOf(video).sort((a, b) => rank(a) - rank(b))) {
      const before = track.mode
      // A track that is off holds nothing: hidden, it is fetched and still not shown.
      if (before === 'disabled') track.mode = 'hidden'
      const element = [...video.querySelectorAll('track')].find((one) => one.track === track)
      if (element && element.readyState < 2) {
        await new Promise((done) => {
          element.addEventListener('load', done)
          element.addEventListener('error', done)
          setTimeout(done, 8000)
        })
      }
      const cues = []
      let size = 0
      for (const cue of track.cues ?? []) {
        const text = cue.getCueAsHTML ? cue.getCueAsHTML().textContent : String(cue.text ?? '')
        size += text.length
        if (size > MOST_CHARS) break
        cues.push([cue.startTime, text])
      }
      track.mode = before
      if (cues.length > 0) return { state: 'captions', language: track.language, cues }
    }
    return { state: 'bare' }
  }

  const bytesOf = async (url) => {
    const response = await fetch(url, { cache: 'force-cache' }).catch(() => {
      throw url.startsWith('blob:') ? 'stream' : 'closed'
    })
    if (!response.ok) throw 'closed'
    if (Number(response.headers.get('content-length')) > MOST_BYTES) throw 'large'
    const pieces = []
    let size = 0
    for await (const piece of response.body) {
      size += piece.length
      if (size > MOST_BYTES) throw 'large'
      pieces.push(piece)
    }
    return new Blob(pieces).arrayBuffer()
  }

  const load = async (sound) => {
    try {
      const bytes = await bytesOf(sound.url)
      // Decoded at the rate the model hears at, by a context that plays to nobody.
      const decoded = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(bytes).catch(() => {
        throw 'unreadable'
      })
      if (decoded.duration > MOST_SECONDS) throw 'long'
      const channels = Array.from({ length: decoded.numberOfChannels }, (_, at) => decoded.getChannelData(at))
      const samples = new Int16Array(decoded.length)
      for (let at = 0; at < samples.length; at++) {
        let sum = 0
        for (const channel of channels) sum += channel[at]
        samples[at] = Math.max(-1, Math.min(1, sum / channels.length)) * 32767
      }
      sound.samples = samples
      sound.state = 'ready'
    } catch (why) {
      sound.state = typeof why === 'string' ? why : 'unreadable'
    }
  }

  const prepare = async (video) => {
    const url = video.currentSrc || video.src || video.querySelector('source')?.src
    if (!url) return { state: 'stream' }
    if (video.duration > MOST_SECONDS && video.duration !== Infinity) return { state: 'long' }
    let sound = globalThis.anarchySound
    if (sound?.url !== url) {
      sound = { url, state: 'loading' }
      sound.done = load(sound)
    }
    keep(sound)
    // Waited for a little: who asks cannot be kept waiting for long.
    if (sound.state === 'loading') await Promise.race([sound.done, sleep(5000)])
    return { state: sound.state, seconds: sound.samples ? sound.samples.length / RATE : 0 }
  }

  /** The middle of the quietest tenth of a second near the end, so that no word is cut. */
  const quietest = (samples, end) => {
    let best = end
    let least = Infinity
    for (let at = end - LOOKS_BACK; at + QUIET <= end; at += QUIET) {
      let energy = 0
      for (let one = at; one < at + QUIET; one++) energy += samples[one] * samples[one]
      if (energy < least) {
        least = energy
        best = at + QUIET / 2
      }
    }
    return best
  }

  const piece = () => {
    const sound = globalThis.anarchySound
    if (sound?.state !== 'ready') return { state: 'gone' }
    const { samples } = sound
    const from = Math.min(samples.length, Math.round(spec.from * RATE))
    let end = Math.min(samples.length, from + spec.seconds * RATE)
    if (end < samples.length) end = quietest(samples, end)
    const bytes = new Uint8Array(samples.buffer, from * 2, (end - from) * 2)
    let written = ''
    for (let at = 0; at < bytes.length; at += 32768) written += String.fromCharCode(...bytes.subarray(at, at + 32768))
    if (end === samples.length) delete globalThis.anarchySound
    else keep(sound)
    return { state: 'piece', pcm: btoa(written), next: end / RATE }
  }

  if (spec.want === 'piece') return piece()
  const { videos, framed } = look()
  const size = (video) => video.clientWidth * video.clientHeight
  // The one with captions, else the longest, else the largest.
  const [video] = videos.sort((a, b) => (tracksOf(b).length > 0) - (tracksOf(a).length > 0) || (b.duration || 0) - (a.duration || 0) || size(b) - size(a))
  if (!video) return { state: 'none', framed }
  if (video.mediaKeys) return { state: 'protected' }
  return spec.want === 'captions' ? captions(video) : prepare(video)
}
