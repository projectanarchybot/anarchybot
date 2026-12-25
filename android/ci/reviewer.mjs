// Fills the server of the reviewer (ci/reviewer) with what a person would have in it, and prints the
// link that invites a second one. Every name is invented.
import { randomUUID } from 'node:crypto'

const [port, code, address] = process.argv.slice(2)
const here = `http://127.0.0.1:${port}`
// What the server takes as its own page: the address people reach it by.
const origin = new URL(address).origin

const entered = await fetch(`${here}/session`, {
  method: 'POST',
  headers: { Origin: origin, 'Content-Type': 'application/json' },
  body: JSON.stringify({ code }),
})
if (!entered.ok) throw new Error(`the code did not enter: ${entered.status}`)
const cookie = entered.headers.getSetCookie().map((one) => one.split(';')[0]).join('; ')

const socket = new WebSocket(`${here.replace('http', 'ws')}/live`, { headers: { Origin: origin, Cookie: cookie } })
const waiting = new Map()
let requests = 0
socket.addEventListener('message', ({ data }) => {
  const frame = JSON.parse(data)
  waiting.get(frame.request)?.(frame)
})

function tell(command) {
  const request = ++requests
  return new Promise((resolve, reject) => {
    const late = setTimeout(() => reject(new Error(`no answer to ${command.type}`)), 20_000)
    waiting.set(request, (frame) => {
      clearTimeout(late)
      if (frame.error) reject(new Error(`${command.type}: ${frame.error}`))
      else resolve(frame)
    })
    socket.send(JSON.stringify({ ...command, request }))
  })
}

await new Promise((resolve, reject) => {
  socket.addEventListener('open', resolve)
  socket.addEventListener('error', () => reject(new Error('no socket')))
})
socket.send(JSON.stringify({ type: 'start', open: [] }))

const bots = [
  ['Nina', 'Ajuda no dia a dia', 'arch', 'orange'],
  ['Tobias', 'Cuida das contas', 'leaf', 'blue'],
]
const ids = []
for (const [name, role, shape, color] of bots) {
  const agentId = randomUUID()
  await tell({ type: 'addBot', agentId, name, role, instructions: role, shape, color })
  ids.push(agentId)
}
// The imitated engine answers `echo` with what follows it.
await tell({
  type: 'create',
  conversationId: randomUUID(),
  agentIds: [ids[0]],
  message: { id: randomUUID(), text: 'echo Posso lembrar contas, montar listas e acompanhar a sua semana.' },
})
const invited = await tell({ type: 'invite', label: 'Marina', role: 'member' })
socket.close()
console.log(invited.link)
