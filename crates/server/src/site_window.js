var path = location.pathname.split('/')
var key = 'anarchy-visit-' + path[2]
var talk = document.getElementById('talk')
var form = document.querySelector('.say')

/** Keeps which talk is of this browser, so that it goes on when the site is loaded again. */
function keep(visit) {
  try {
    localStorage.setItem(key, visit)
  } catch (error) {
    // Without storage the talk lasts as long as the frame.
  }
}

if (path[3]) keep(path[3])
else
  try {
    var kept = localStorage.getItem(key)
    if (kept) location.replace(path.join('/') + '/' + kept)
  } catch (error) {
    // The same.
  }

// The talk is added to where it is, without loading the page again: a screen reader then hears
// each line once, and what was typed stays when it cannot be sent.
if (form) {
  var here = form.getAttribute('action')
  var input = form.elements.text
  var sending = false

  var paragraph = function (name, text) {
    var one = document.createElement('p')
    one.className = name
    one.textContent = text
    return one
  }
  var down = function () {
    talk.scrollTop = talk.scrollHeight
  }
  /** The lines end where what is said below them, or the call for a person, begins. */
  var end = function () {
    return talk.querySelector('[role=status], .call')
  }
  var clear = function () {
    talk.querySelectorAll('.hint').forEach(function (hint) {
      hint.remove()
    })
  }
  var say = function (note) {
    clear()
    talk.insertBefore(note, talk.querySelector('.call'))
    down()
  }
  var read = function (answer) {
    // Turned off meanwhile: loaded again, the window says so.
    if (answer.status === 404) location.reload()
    if (!answer.ok) throw answer.status
    return answer.text()
  }
  /** Adds what the server has and the window does not. Gives whether `mine`, just written, was taken. */
  var show = function (html, mine) {
    var now = new DOMParser().parseFromString(html, 'text/html').getElementById('talk')
    if (!now) return false
    var shown = talk.querySelectorAll('[data-at]')
    var last = shown.length ? Number(shown[shown.length - 1].getAttribute('data-at')) : 0
    var fresh = Array.from(now.querySelectorAll('[data-at]')).filter(function (line) {
      return Number(line.getAttribute('data-at')) > last
    })
    var own =
      mine &&
      fresh.filter(function (line) {
        return line.classList.contains('mine')
      })[0]
    var passed = false
    if (fresh.length) clear()
    fresh.forEach(function (line) {
      // What was just written is on screen already: said again, it would be heard twice.
      if (line === own) passed = true
      else talk.insertBefore(line, own && !passed ? mine : end())
    })
    if (own) mine.setAttribute('data-at', own.getAttribute('data-at'))
    var call = now.querySelector('.call')
    if (call && !talk.querySelector('.call')) talk.append(call)
    var note = now.querySelector('[role=status]')
    if (note) say(note)
    else if (fresh.length) down()
    return Boolean(own)
  }
  var busy = function (on) {
    sending = on
    document.querySelectorAll('button').forEach(function (button) {
      button.setAttribute('aria-disabled', on)
    })
  }

  /** Puts on screen what was just written, and the mark of an answer on its way. */
  var written = function (text) {
    var mine = paragraph('said mine', text)
    var you = document.createElement('span')
    you.className = 'unseen'
    you.textContent = talk.getAttribute('data-you')
    mine.prepend(you)
    var waiting = paragraph('said waiting', '…')
    waiting.setAttribute('aria-hidden', 'true')
    talk.insertBefore(mine, end())
    talk.insertBefore(waiting, end())
    down()
    input.value = ''
    return { mine: mine, waiting: waiting }
  }

  down()
  document.addEventListener('submit', function (event) {
    event.preventDefault()
    if (sending) return
    var sent = event.target
    // Read before the field is emptied.
    var body = new FormData(sent)
    var text = input.value
    clear()
    var shown = sent === form ? written(text) : {}
    /** The answer came, or will not: the mark goes, and what was not taken is back in the field. */
    var settle = function (taken) {
      if (shown.waiting) shown.waiting.remove()
      if (taken || !shown.mine) return
      shown.mine.remove()
      if (!input.value) input.value = text
    }
    busy(true)
    fetch(sent.getAttribute('action'), { method: 'POST', body: body })
      .then(read)
      .then(function (html) {
        var taken = show(html, shown.mine)
        settle(taken)
        if (taken) keep(here.split('/')[3])
      })
      .catch(function () {
        settle(false)
        var note = paragraph('hint', talk.getAttribute('data-failed'))
        note.setAttribute('role', 'status')
        say(note)
      })
      .then(function () {
        busy(false)
      })
  })
  // What a person answers later shows up by itself.
  setInterval(function () {
    if (document.hidden || sending || !talk.querySelector('[data-at]')) return
    fetch(here)
      .then(read)
      .then(function (html) {
        if (!sending) show(html)
      })
      .catch(function () {
        // Asked again in a moment.
      })
  }, 10000)
}
