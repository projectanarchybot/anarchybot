// What a page shows of the proof it asks of a person, and where. Only read, but for bringing it into
// view when asked to: nothing in it is touched.
((bring) => {
  const named = /captcha|turnstile/i
  const widgets = 'iframe[src*="captcha" i],iframe[src*="turnstile" i],iframe[src*="challenge" i],'
    + 'iframe[title*="captcha" i],iframe[title*="challenge" i],iframe[title*="robot" i],iframe[title*="robô" i],'
    + '[class*="captcha" i],[class*="turnstile" i],[id*="captcha" i],input[name*="captcha" i]'
  const found = []
  let answers = 0
  let answered = 0
  const shows = (one) => {
    // A badge that only watches the page asks nothing of anybody.
    if (one.closest('.grecaptcha-badge') || one.src?.includes('size=invisible')) return false
    const box = one.getBoundingClientRect()
    return box.width > 20 && box.height > 20 && one.checkVisibility({ visibilityProperty: true, opacityProperty: true })
  }
  const look = (root, frame) => {
    // Where a widget leaves what was proven, for its form to send.
    for (const one of root.querySelectorAll('[name$="-response"]')) {
      if (!named.test(one.name)) continue
      answers++
      if (one.value) answered++
    }
    for (const one of root.querySelectorAll(widgets)) if (shows(one)) found.push({ one, frame })
    // A frame of another site keeps its document to itself.
    for (const inner of root.querySelectorAll('iframe')) if (inner.contentDocument) look(inner.contentDocument, inner)
  }
  look(document)
  // The smallest of them is the box, or its frame, and not what holds it.
  const size = ({ one }) => one.getBoundingClientRect().width * one.getBoundingClientRect().height
  const [first] = found.sort((a, b) => size(a) - size(b))
  let at = null
  if (first) {
    const stands = () => {
      const box = first.one.getBoundingClientRect()
      const from = first.frame?.getBoundingClientRect() ?? { x: 0, y: 0 }
      return { x: from.x + box.x, y: from.y + box.y, width: box.width, height: box.height }
    }
    let now = stands()
    const outside = now.x < 0 || now.y < 0 || now.x + now.width > innerWidth || now.y + now.height > innerHeight
    if (bring && outside) {
      first.one.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' })
      now = stands()
    }
    at = { ...now, framed: first.one.tagName === 'IFRAME' }
  }
  return { url: location.href.split('#')[0], done: document.readyState === 'complete', asked: found.length > 0, at, answers, answered }
})
