// Run in a world of its own, where no script of the page can change what is seen or done.
// Without elements it finds the fields; with them it checks again and fills exactly those in one
// go, so that nothing of the page runs between the check and the writing.
function (spec, ...held) {
  const siteOf = (url) =>
    `${url.protocol}//${url.hostname.replace(/^www\./, '').replace(/\.$/, '')}${url.port ? `:${url.port}` : ''}`
  const here = (url) => ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname)

  // The frame of the field and every one above it, up to the page itself.
  const ofSite = (element) => {
    try {
      for (let view = element.ownerDocument.defaultView; ; view = view.parent) {
        if (siteOf(view.location) !== spec.site) return false
        if (view === view.parent) return true
      }
    } catch {
      return false
    }
  }

  // Drawn, not faded out, big enough to be seen and with nothing over it, frames included.
  const seen = (element) => {
    for (let at = element; at; at = at.ownerDocument.defaultView.frameElement) {
      if (!at.checkVisibility({ opacityProperty: true, visibilityProperty: true, contentVisibilityAuto: true })) return false
      let opacity = 1
      for (let up = at; up; up = up.parentElement ?? up.getRootNode().host) opacity *= Number(getComputedStyle(up).opacity)
      if (opacity < 0.2) return false
      at.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      const box = at.getBoundingClientRect()
      if (box.width < 10 || box.height < 8) return false
      const hit = at.getRootNode().elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)
      if (!hit || !(at.contains(hit) || [...(at.labels ?? [])].some((label) => label.contains(hit)))) return false
    }
    return true
  }
  const open = (field) => field.isConnected && !field.disabled && !field.readOnly && ofSite(field) && seen(field)

  // Reading what a button would send writes nothing, so it is asked of any site.
  const reads = spec.want === 'last'
  if (!reads && siteOf(location) !== spec.site) return held.length ? { status: 'otherSite' } : [JSON.stringify({ status: 'otherSite' })]

  const hints = (field) => (field.getAttribute('autocomplete') ?? '').toLowerCase().split(/\s+/)
  const words = (field) =>
    [field.name, field.id, field.placeholder, field.getAttribute('aria-label'), ...[...(field.labels ?? [])].map((label) => label.textContent)]
      .join(' ')
      .toLowerCase()
  const attribute = (element, name) => Element.prototype.getAttribute.call(element, name)

  // The amount is what the buttons of the form and the lines of the total say.
  const amountTexts = (form) => {
    const buttons = [...form.querySelectorAll('button, input[type=submit]')]
      .filter((button) => button.checkVisibility())
      .map((button) => button.textContent.trim() || button.value)
    const total = (line) => /total|a pagar/i.test(line ?? '') && !/sub.?total/i.test(line)
    // The sum may be on the line after the one that says it is the total.
    const lines = [...new Set([document, form.ownerDocument])].flatMap((page) =>
      page.body.innerText
        .split('\n')
        .filter((line) => line.trim())
        .filter((line, at, all) => total(line) || total(all[at - 1])),
    )
    return [...buttons, ...lines]
  }

  if (reads) {
    const [button] = held
    const form = button.form ?? button.closest('form')
    const secret = (field) =>
      ['password', 'file'].includes(field.type) ||
      /\bcc-|password|one-time-code/.test(hints(field).join(' ')) ||
      /senha|password|cvv|cvc|card|cart[aã]o|c[oó]digo de seguran/.test(words(field))
    // Without the words of what is inside it, such as the options of a list.
    const textOf = (label, field) =>
      [...(label?.childNodes ?? [])].filter((node) => node !== field && !node.contains(field)).map((node) => node.textContent).join(' ')
    const fields = []
    const sent = []
    for (const field of form ? form.elements : document.querySelectorAll('input, select, textarea')) {
      if (!field.matches('input, select, textarea') || ['submit', 'button', 'reset', 'image'].includes(field.type) || secret(field)) continue
      const chosen = ['checkbox', 'radio'].includes(field.type)
      const value = field.tagName === 'SELECT' ? [...field.selectedOptions].map((one) => one.label).join(', ') : field.value
      sent.push([field.name, value, field.checked])
      if (field.type === 'hidden' || (chosen && !field.checked) || !value.trim()) continue
      const own = textOf(field.labels?.[0], field).trim() || attribute(field, 'aria-label') || attribute(field, 'placeholder') || field.name
      const group = field.type === 'radio' && field.closest('fieldset')?.querySelector('legend')?.textContent
      if (field.type === 'radio') fields.push([(group || field.name).trim(), own])
      else fields.push([own, field.type === 'checkbox' ? '✓' : value])
    }
    const page = form ?? document.body
    const money = document.body.innerText.split('\n').filter((line) => /(R\$|US\$|\$|€|£)\s*\d|\d\s*€/.test(line))
    const totals = amountTexts(page)
    return { fields, totals, state: JSON.stringify([sent, money, totals]) }
  }

  if (!held.length) {
    const fields = []
    const walk = (root) => {
      for (const element of root.querySelectorAll('*')) {
        if (element.matches('input, select')) fields.push(element)
        if (element.shadowRoot) walk(element.shadowRoot)
        if (element.tagName === 'IFRAME' && element.contentDocument) walk(element.contentDocument)
      }
    }
    walk(document)
    const nameable = (field) => ['text', 'email', 'tel'].includes(field.type)
    const nameBefore = (password) =>
      fields
        .slice(0, fields.indexOf(password))
        .findLast((field) => nameable(field) && field.form === password.form && field.ownerDocument === password.ownerDocument && open(field))
    const found = []
    const roles = []
    const take = (role, field) => {
      if (!field || found.includes(field)) return
      roles.push(role)
      found.push(field)
    }

    if (spec.want === 'signIn') {
      const password = fields.find((field) => field.type === 'password' && !hints(field).includes('new-password') && open(field))
      if (password) {
        take('user', nameBefore(password))
        take('password', password)
      } else {
        // A way in that asks for the name first.
        take(
          'user',
          fields.find(
            (field) =>
              nameable(field) &&
              field.form &&
              (hints(field).includes('username') || field.type === 'email' || /user|login|e-?mail|usu[aá]rio|\bcpf\b/.test(words(field))) &&
              open(field),
          ),
        )
      }
    } else if (spec.want === 'newPassword') {
      let passwords = fields.filter((field) => field.type === 'password' && !hints(field).includes('current-password') && open(field))
      const fresh = passwords.filter((field) => hints(field).includes('new-password'))
      if (fresh.length) passwords = fresh
      passwords = passwords.filter((field) => field.form === passwords[0].form)
      if (passwords.length) take('user', nameBefore(passwords[0]))
      for (const password of passwords) take('password', password)
    } else if (spec.want === 'card') {
      const pick = (role, token, pattern, form) => {
        const fits = (field) => (form === undefined || field.form === form) && !found.includes(field)
        const field =
          fields.find((field) => fits(field) && hints(field).includes(token) && open(field)) ??
          fields.find((field) => fits(field) && field.type !== 'hidden' && pattern.test(words(field)) && open(field))
        take(role, field)
        return field
      }
      const number = pick('number', 'cc-number', /card.?number|ccnumber|n[uú]mero do cart[aã]o/)
      if (number?.form) {
        pick('holder', 'cc-name', /name on card|nome (no|impresso)|card.?holder|titular/, number.form)
        pick('month', 'cc-exp-month', /exp.*month|m[eê]s.*(validade|venc)|(validade|venc).*m[eê]s/, number.form)
        pick('year', 'cc-exp-year', /exp.*year|ano.*(validade|venc)|(validade|venc).*ano/, number.form)
        pick('expiry', 'cc-exp', /expir|validade|vencimento/, number.form)
        pick('code', 'cc-csc', /cvv|cvc|security.?code|c[oó]digo de seguran/, number.form)
      } else {
        roles.length = found.length = 0
      }
    } else {
      const known = {
        name: ['name', /\b(full.?name|nome completo|seu nome|your name)\b|^(name|nome)\b/],
        given: ['given-name', /first.?name|primeiro nome/],
        family: ['family-name', /last.?name|sobrenome/],
        email: ['email', /e-?mail/],
        tel: ['tel', /\b(tel|phone|telefone|celular|whatsapp)\b/],
        street: ['street-address', /street|endere[cç]o|\brua\b|logradouro/],
        city: ['address-level2', /\bcity\b|cidade/],
        region: ['address-level1', /\bstate\b|estado|\buf\b|prov[ií]ncia/],
        postcode: ['postal-code', /\bcep\b|zip|postal/],
      }
      const also = { tel: 'tel-national', street: 'address-line1' }
      let form
      for (const role of spec.roles.length ? spec.roles : Object.keys(known)) {
        const [token, pattern] = known[role]
        const fits = (field) =>
          ['text', 'email', 'tel', 'search', 'select-one'].includes(field.type) &&
          !found.includes(field) &&
          (form === undefined || field.form === form)
        const field =
          fields.find((field) => fits(field) && (hints(field).includes(token) || hints(field).includes(also[role])) && open(field)) ??
          fields.find((field) => fits(field) && pattern.test(words(field)) && open(field))
        if (!field) continue
        form = field.form
        if (!field.value || field.tagName === 'SELECT') take(role, field)
      }
    }

    const user = found[roles.indexOf('user')]?.value ?? ''
    const texts = spec.want === 'card' && found.length ? amountTexts(found[0].form) : []
    return [JSON.stringify({ status: found.length ? 'found' : 'none', roles, user, texts }), ...found]
  }

  const form = held[0].form
  if (!held.every((field) => field.form === form && open(field))) return { status: 'moved' }
  const passwords = held.filter((_, at) => spec.roles[at] === 'password')
  if (!passwords.every((field) => field.type === 'password')) return { status: 'moved' }
  if (spec.want === 'card' && JSON.stringify(amountTexts(form)) !== JSON.stringify(spec.texts)) return { status: 'amount' }

  const button = form && [...form.querySelectorAll('button, input[type=submit], input[type=image]')].find((one) => ['submit', 'image'].includes(one.type))
  // Where it would be sent, as it is right now.
  const safe = () => {
    if (!form) return true
    const action = (button && attribute(button, 'formaction')) || attribute(form, 'action') || form.ownerDocument.URL
    const url = new URL(action, form.ownerDocument.baseURI)
    return url.protocol === 'https:' || (url.protocol === 'http:' && here(url))
  }
  if (!safe()) return { status: 'insecure' }

  const write = (field, values) => {
    if (field.tagName === 'SELECT') {
      const option = [...field.options].find((one) => values.includes(one.value) || values.includes(one.label.trim()))
      if (!option) return
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(field, option.value)
    } else {
      const value = values.find((one) => field.maxLength < 0 || one.length <= field.maxLength) ?? values[0]
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, value)
    }
    for (const type of ['input', 'change']) field.dispatchEvent(new Event(type, { bubbles: true, composed: true }))
  }
  for (const [at, field] of held.entries()) {
    const role = spec.roles[at]
    const values = spec.values[role]
    if (!values || (role === 'user' && spec.want === 'newPassword' && field.value)) continue
    // Stays hidden even if the page shows it as text.
    if (role === 'password') field.style.setProperty('-webkit-text-security', 'disc', 'important')
    write(field, values)
  }

  if (!spec.submit || !form) return { status: 'filled' }
  if (!held.every((field) => field.form === form) || !safe()) return { status: 'insecure' }
  if (!HTMLFormElement.prototype.checkValidity.call(form)) return { status: 'filled' }
  // A form that would put what was written into the address is left unsent.
  let sent = true
  const posted = (attribute(form, 'method') ?? '').toLowerCase() === 'post'
  const hold = (event) => {
    if (!posted && !event.defaultPrevented) {
      event.preventDefault()
      sent = false
    }
  }
  addEventListener('submit', hold)
  HTMLFormElement.prototype.requestSubmit.call(form, button ?? null)
  removeEventListener('submit', hold)
  return { status: sent ? 'sent' : 'filled' }
}
