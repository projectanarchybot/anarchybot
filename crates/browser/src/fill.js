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
  // A field that hides what is typed asks for a password, whatever kind it says it is.
  const masked = (field) => (getComputedStyle(field).webkitTextSecurity || 'none') !== 'none'
  const asPassword = (field) => field.type === 'password' || (['text', 'tel', 'number', 'search'].includes(field.type) && masked(field))

  // Reading what a button would send writes nothing, so it is asked of any site.
  const reads = spec.want === 'last'
  if (!reads && siteOf(location) !== spec.site) return held.length ? { status: 'otherSite' } : [JSON.stringify({ status: 'otherSite' })]

  const hints = (field) => (field.getAttribute('autocomplete') ?? '').toLowerCase().split(/\s+/)
  const words = (field) =>
    [field.name, field.id, field.placeholder, field.getAttribute('aria-label'), ...[...(field.labels ?? [])].map((label) => label.textContent)]
      .join(' ')
      .toLowerCase()
  const attribute = (element, name) => Element.prototype.getAttribute.call(element, name)

  // Words only the field of a code of entry has, also when it hides what is typed.
  const ONE_TIME = /one.?time|\botp\b|totp|\b2fa\b|verification code|authentication code|c[oó]digo de verifica/
  const ENTRY_CODE = /two.?(factor|step)|\bmfa\b|verification|verifica[cç][aã]o|authenticat|autentica|passcode|security.?code|c[oó]digo de (seguran|acesso|confirma|entrada)/
  // Never a code of entry: another kind of code, or a proof of being human, which is the person's.
  const OTHER_CODE = /postal|zip|\bcep\b|coupon|cupom|promo|discount|desconto|gift|voucher|referral|indica|card|cart[aã]o|cvv|cvc|country|area|\bddd\b|barcode|captcha/
  const typed = (field) => ['text', 'tel', 'number'].includes(field.type)
  const isCode = (field) => {
    const said = words(field)
    if (OTHER_CODE.test(said) || hints(field).some((hint) => hint.startsWith('cc-') || hint === 'postal-code')) return false
    if (hints(field).includes('one-time-code')) return typed(field) || field.type === 'password'
    if (field.type === 'password') return ONE_TIME.test(said)
    if (!typed(field)) return false
    const alone = [field.name, field.id, field.placeholder, attribute(field, 'aria-label')].some((one) => /^\s*(code|c[oó]digo)\s*$/i.test(one ?? ''))
    return alone || ONE_TIME.test(said) || ENTRY_CODE.test(said)
  }
  // The field of a code among these, or the boxes that take it one digit each.
  const codeFields = (fields) => {
    const boxes = fields.filter((field) => field.maxLength === 1 && (typed(field) || field.type === 'password') && open(field))
    const row = boxes.filter((field) => field.form === boxes[0].form)
    if (row.length >= 4 && row.length <= 8) {
      const around = (row[0].form ?? row[0].ownerDocument.body).innerText.toLowerCase()
      if (row.some(isCode) || ONE_TIME.test(around) || ENTRY_CODE.test(around) || /c[oó]digo|\bcode\b/.test(around)) return row
    }
    const one = fields.find((field) => isCode(field) && open(field))
    return one ? [one] : []
  }
  // What a field of a password says when it takes a new one, and when it takes the one there was.
  const NEW_PASSWORD =
    /(new|nov[ao]|nuev[ao])[\s_-]*(password|passwd|pass\b|pwd|senha|contrase|clave)|(password|passwd|pwd|senha|contrase[nñ]a|clave)[\s_-]*(new|nov[ao]|nuev[ao])(?![a-z])|confirm|repeat|repetir|repita|re-?(type|enter)|again|novamente|de novo|otra vez|(create|choose|set)\b.{0,20}(password|passcode)|(crie|criar|escolha|defina|cadastre)\b.{0,20}senha|(cree|crea|crear|elija|elige|elegir|define)\b.{0,20}(contrase|clave)/
  const OLD_PASSWORD = /(current|old|atual|actual|antig[au]|anterior)(?![a-z])|(current|old)[\s_-]?(password|passwd|pass|pwd)/
  const namedBy = (field) =>
    (field.getAttribute('aria-labelledby') ?? '')
      .split(/\s+/)
      .map((id) => field.getRootNode().getElementById(id)?.textContent ?? '')
      .join(' ')
      .toLowerCase()

  // What a page says of a password it did not take.
  const REFUSED =
    /(senha|usu[aá]rio|e-?mail|credenciais|password|credentials|login)[^.\n]{0,40}(incorret|inv[aá]lid|errad|n[aã]o (confere|reconhecid)|wrong|incorrect|invalid|not (match|recognized))|(incorrect|invalid|wrong) (password|credentials|login|e-?mail|username)/i

  const labelOf = (button) => button.textContent.trim() || button.value
  const submitOf = (form) =>
    form && [...form.querySelectorAll('button, input[type=submit], input[type=image]')].find((one) => ['submit', 'image'].includes(one.type))
  const moneyLines = () => document.body.innerText.split('\n').filter((line) => /(R\$|US\$|\$|€|£)\s*\d|\d\s*€/.test(line))
  // All a form says, for what tells that a sum is not the whole of what is paid. Longer than this,
  // it is not looked through, and nothing is sure.
  const saidBy = (element) => (element.innerText.length > 20000 ? null : element.innerText)

  // The amount is what the buttons of the form and the lines of the total say.
  const amountTexts = (form) => {
    const buttons = [...form.querySelectorAll('button, input[type=submit]')]
      .filter((button) => button.checkVisibility())
      .map(labelOf)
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
      field.type === 'file' ||
      asPassword(field) ||
      /\bcc-|password|one-time-code/.test(hints(field).join(' ')) ||
      /senha|password|cvv|cvc|card|cart[aã]o|c[oó]digo de seguran/.test(words(field))
    // Without the words of what is inside it, such as the options of a list.
    const textOf = (label, field) =>
      [...(label?.childNodes ?? [])].filter((node) => node !== field && !node.contains(field)).map((node) => node.textContent).join(' ')
    const fields = []
    const sent = []
    // Whether there is something only the person types still to be seen.
    let asksSecret = false
    for (const field of form ? form.elements : document.querySelectorAll('input, select, textarea')) {
      if (!field.matches('input, select, textarea') || ['submit', 'button', 'reset', 'image'].includes(field.type)) continue
      if (secret(field)) {
        asksSecret ||= (typed(field) || asPassword(field)) && field.checkVisibility()
        continue
      }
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
    const money = moneyLines()
    const totals = amountTexts(page)
    return { fields, totals, state: JSON.stringify([sent, money, totals]), money, said: saidBy(page), asksSecret }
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
    const nameable = (field) => ['text', 'email', 'tel'].includes(field.type) && !masked(field) && !isCode(field)
    const nameBefore = (password) =>
      fields
        .slice(0, fields.indexOf(password))
        .findLast((field) => nameable(field) && field.form === password.form && field.ownerDocument === password.ownerDocument && open(field))
    // A second field of a password in the same form is where a new one is typed again.
    const beside = (field) =>
      fields.some(
        (other) =>
          other !== field &&
          asPassword(other) &&
          other.form === field.form &&
          other.ownerDocument === field.ownerDocument &&
          other.maxLength !== 1 &&
          !isCode(other) &&
          open(other),
      )
    // The mark of the page is taken at its word; without one, what it says of the field tells. In
    // doubt it is a new one: nothing that was kept is written there.
    const asksNew = (field) =>
      hints(field).includes('new-password') ||
      (!hints(field).includes('current-password') && NEW_PASSWORD.test(`${words(field)} ${namedBy(field)}`)) ||
      beside(field)
    // The forms that ask for a new password, of a page with none to enter by.
    let newOnes = []
    const found = []
    const roles = []
    const take = (role, field) => {
      if (!field || found.includes(field)) return
      roles.push(role)
      found.push(field)
    }

    if (spec.want === 'code') {
      for (const field of codeFields(fields)) take('code', field)
    } else if (spec.want === 'signIn') {
      const password = fields.find((field) => asPassword(field) && !asksNew(field) && !isCode(field) && open(field))
      if (password) {
        take('user', nameBefore(password))
        take('password', password)
        // A way in that asks for the code together with the password.
        for (const field of codeFields(fields.filter((field) => field.form === password.form))) take('code', field)
      } else {
        newOnes = fields.filter((field) => asPassword(field) && !isCode(field) && open(field) && asksNew(field)).map((field) => field.form)
        // A way in that asks for the name first.
        take(
          'user',
          fields.find(
            (field) =>
              nameable(field) &&
              field.form &&
              !newOnes.includes(field.form) &&
              (hints(field).includes('username') || field.type === 'email' || /user|login|e-?mail|usu[aá]rio|\bcpf\b/.test(words(field))) &&
              open(field),
          ),
        )
        for (const field of codeFields(fields)) take('code', field)
      }
    } else if (spec.want === 'newPassword') {
      let passwords = fields.filter((field) => asPassword(field) && !hints(field).includes('current-password') && open(field))
      const fresh = passwords.filter((field) => hints(field).includes('new-password'))
      if (fresh.length) passwords = fresh
      else passwords = passwords.filter((field) => !OLD_PASSWORD.test(`${words(field)} ${namedBy(field)}`))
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
    const paying = spec.want === 'card' && found.length ? found[0].form : null
    const texts = paying ? amountTexts(paying) : []
    const button = submitOf(paying)
    const bill = paying ? { button: button ? labelOf(button) : '', money: moneyLines(), said: saidBy(paying) } : undefined
    // Whether the way in looks like one that did not take what was written.
    const password = found[roles.indexOf('password')]
    const wrong =
      spec.want === 'signIn' &&
      password !== undefined &&
      (password.value === '' || attribute(password, 'aria-invalid') === 'true' || REFUSED.test(password.ownerDocument.body.innerText))
    const status = found.length ? 'found' : newOnes.length ? 'newPassword' : 'none'
    return [JSON.stringify({ status, roles, user, texts, wrong, ...bill }), ...found]
  }

  const form = held[0].form
  if (!held.every((field) => field.form === form && open(field))) return { status: 'moved' }
  const passwords = held.filter((_, at) => spec.roles[at] === 'password')
  if (!passwords.every(asPassword)) return { status: 'moved' }
  const sameAmount = () => spec.want !== 'card' || JSON.stringify(amountTexts(form)) === JSON.stringify(spec.texts)
  if (!sameAmount()) return { status: 'amount' }

  const button = submitOf(form)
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
  // A code split into boxes goes one digit to each.
  const boxes = spec.roles.filter((role) => role === 'code').length
  if (boxes > 1 && spec.values.code && spec.values.code[0].length !== boxes) return { status: 'moved' }
  let box = 0
  for (const [at, field] of held.entries()) {
    const role = spec.roles[at]
    let values = spec.values[role]
    if (role === 'code' && values && boxes > 1) values = [values[0][box++]]
    if (!values || (role === 'user' && spec.want === 'newPassword' && field.value)) continue
    // Stays hidden even if the page shows it as text.
    if (role === 'password') field.style.setProperty('-webkit-text-security', 'disc', 'important')
    write(field, values)
  }

  if (!spec.submit || !form) return { status: 'filled' }
  if (!held.every((field) => field.form === form) || !safe()) return { status: 'insecure' }
  // Without the person's yes, a page that changes the sum as the card is typed is not paid.
  if (spec.alone && !sameAmount()) return { status: 'amount' }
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
