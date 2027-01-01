// Removes a server as its owner does on the screen, with no copy, and ends when the erasing
// starts, which is after the five minutes in which it can be given up.
// `node remove-from-screen.mjs <origin> <cookie of an owner> [code left beside the server]`
// Writes what the screen is told of how the program goes.
const [origin, cookie, code] = process.argv.slice(2)
const patience = setTimeout(() => stop('nothing was erased in seven minutes'), 7 * 60_000)

function stop(why) {
  console.error(why)
  process.exit(1)
}

const socket = new WebSocket(`${origin.replace(/^http/, 'ws')}/live`, { headers: { cookie, origin } })
let asked = false
socket.onopen = () => socket.send(JSON.stringify({ type: 'start', open: [] }))
socket.onerror = () => stop('the socket failed')
socket.onclose = () => stop('the server closed before saying it was erasing')
socket.onmessage = ({ data }) => {
  const frame = JSON.parse(data)
  if (frame.request === 1 && frame.error) stop(`refused: ${frame.reason}`)
  if (frame.type !== 'workspace') return
  const { serverName = 'anarchy', removal } = frame.workspace
  if (!asked) {
    asked = true
    socket.send(JSON.stringify({ request: 1, type: 'removeServer', name: serverName, copy: false, code }))
  }
  if (removal?.erasing) {
    console.log(removal.command ?? (removal.programGoes ? 'the program goes too' : 'the program stays'))
    clearTimeout(patience)
    process.exit(0)
  }
}
