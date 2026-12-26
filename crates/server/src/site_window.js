var path = location.pathname.split('/')
var key = 'anarchy-visit-' + path[2]
var talk = document.getElementById('talk')
if (talk) talk.scrollTop = talk.scrollHeight
try {
  var kept = localStorage.getItem(key)
  if (path[3]) localStorage.setItem(key, path[3])
  else if (kept) location.replace(path.join('/') + '/' + kept)
} catch (error) {
  // Without storage the talk lasts as long as the frame.
}
var form = document.querySelector('.say')
if (form)
  form.addEventListener('submit', function () {
    var mine = document.createElement('p')
    mine.className = 'said mine'
    mine.textContent = form.elements.text.value
    var waiting = document.createElement('p')
    waiting.className = 'said waiting'
    waiting.textContent = '…'
    talk.append(mine, waiting)
    talk.scrollTop = talk.scrollHeight
    form.querySelector('button').disabled = true
  })
// What a person answers later shows up by itself.
if (talk && path[3])
  setInterval(function () {
    if (document.hidden) return
    fetch(location.pathname)
      .then(function (answer) {
        return answer.ok ? answer.text() : ''
      })
      .then(function (text) {
        var now = new DOMParser().parseFromString(text, 'text/html').getElementById('talk')
        if (!now || now.querySelectorAll('.said').length <= talk.querySelectorAll('.said').length) return
        talk.innerHTML = now.innerHTML
        talk.scrollTop = talk.scrollHeight
      })
  }, 10000)
