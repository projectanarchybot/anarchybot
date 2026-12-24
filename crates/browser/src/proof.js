// What a page shows of the proof it asks of a person. Only read: nothing in it is touched.
(() => {
  const named = /captcha|turnstile/i
  const widgets = 'iframe[src*="captcha" i],iframe[src*="turnstile" i],iframe[src*="challenge" i],'
    + 'iframe[title*="captcha" i],iframe[title*="challenge" i],iframe[title*="robot" i],iframe[title*="robô" i],'
    + '[class*="captcha" i],[class*="turnstile" i],[id*="captcha" i],input[name*="captcha" i]'
  let asked = false
  let answers = 0
  let answered = 0
  const shows = (one) => {
    // A badge that only watches the page asks nothing of anybody.
    if (one.closest('.grecaptcha-badge') || one.src?.includes('size=invisible')) return false
    const box = one.getBoundingClientRect()
    return box.width > 20 && box.height > 20 && one.checkVisibility({ visibilityProperty: true, opacityProperty: true })
  }
  const look = (root) => {
    // Where a widget leaves what was proven, for its form to send.
    for (const one of root.querySelectorAll('[name$="-response"]')) {
      if (!named.test(one.name)) continue
      answers++
      if (one.value) answered++
    }
    asked ||= [...root.querySelectorAll(widgets)].some(shows)
    // A frame of another site keeps its document to itself.
    for (const frame of root.querySelectorAll('iframe')) if (frame.contentDocument) look(frame.contentDocument)
  }
  look(document)
  return { url: location.href.split('#')[0], done: document.readyState === 'complete', asked, answers, answered }
})()
