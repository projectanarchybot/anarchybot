// One turn of a bot on the server installed by `windows-command-try.ps1`, asked as a tab asks:
// `node windows-bots-turn.mjs <name of the server> <cookie>`. The tool that answers is the fake
// one, put where the account of the bots has its own. The browser of the bots is then asked who it
// is, by the pipes the server drives it through.
// `node windows-bots-turn.mjs <name> <cookie> <copy that stands for the browser> <its folder>`
import { spawn } from 'node:child_process'
import { randomUUID } from 'node:crypto'

const [name, cookie, browser, folder] = process.argv.slice(2)
const socket = new WebSocket(`wss://${name}/live`, { headers: { cookie, origin: `https://${name}` } })
const heard = []
const conversationId = randomUUID()
const agentId = randomUUID()
let request = 0
let said = ''

const ask = (command) => socket.send(JSON.stringify({ ...command, request: ++request }))

function end(code, why) {
  console.log(why)
  if (code) console.log(heard.slice(-40).join('\n'))
  process.exit(code)
}

function drive() {
  const words = ['--headless=new', '--no-first-run', `--user-data-dir=${folder}`, '--remote-debugging-pipe']
  const program = spawn(browser, [...words, '--remote-debugging-io-pipes=through', 'about:blank'])
  let told = ''
  program.stderr.on('data', (piece) => heard.push(String(piece).slice(0, 400)))
  program.on('exit', (code) => end(1, `the browser ended: ${code}`))
  program.stdout.on('data', (piece) => {
    told += piece
    const product = /"product":"([^"]+)"/.exec(told)?.[1]
    if (product === undefined) return
    program.removeAllListeners('exit')
    program.kill()
    end(0, `the browser answered: ${product}`)
  })
  program.stdin.write('{"id":1,"method":"Browser.getVersion"}\0')
}

setTimeout(() => end(1, 'no answer in two minutes'), 120_000)
socket.addEventListener('close', (event) => end(1, `the server closed the line: ${event.code}`))
socket.addEventListener('message', ({ data }) => {
  heard.push(String(data).slice(0, 400))
  const frame = JSON.parse(data)
  if (frame.error) end(1, `refused: ${frame.error}`)
  if (frame.type === 'welcome') socket.send(JSON.stringify({ type: 'start', contract: frame.contract, open: [] }))
  if (frame.type === 'workspace' && request === 0) {
    const profile = {
      name: `Prova${Date.now()}`, role: '', instructions: '', engine: 'claude',
      model: frame.workspace.models.claude[0] ?? '', shape: 'arch', color: 'orange', autonomy: 'act',
      tools: { files: true, commands: true, web: false, browser: false, connectors: [], skills: [] },
      team: { delegates: false, calls: [], depth: 1 },
    }
    ask({ type: 'createAgent', agentId, profile })
    const message = { id: randomUUID(), text: 'echo a turn of the account of the bots', quotes: [], uses: [] }
    ask({ type: 'create', conversationId, agentIds: [agentId], message })
  }
  if (frame.conversationId !== conversationId) return
  if (frame.type === 'text') said += frame.text
  if (frame.type === 'closed') {
    if (!said.includes('account of the bots')) end(1, `the turn ended saying: ${said}`)
    console.log(`the bot answered: ${said}`)
    drive()
  }
})
