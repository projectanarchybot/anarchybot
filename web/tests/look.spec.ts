import { expect, test, type Locator, type Page } from '@playwright/test'
import { SCENES, type BackgroundWay, type Doing, type Scene, type Workspace } from '../src/lib/protocol'
import { botList, contacts, folded, groupList, itemOf, lineOf, moreOf, openMore, unfolded } from './arranged'
import { pictureFillsRoom } from './browserPicture'
import { changeBackground, givePhoto } from './chooser'
import { askApart, nameButton, openModels, openPanel } from './conversationMenu'
import { demoApp } from './demoApp'
import { givenAsDrawn, imitatedPanel } from './extensionPanel'
import { atCareHour, atDrawingHour, atMeetingDay } from './drawingDay'
import { fillPaying, payDialog, receipt, trustCard } from './paying'
import { Server, showCart, workspace } from './imitated'
import { jumpList, showTrip, trip } from './longScene'
import { makeFolder, saveGroup } from './organize'
import { tryOwnTool } from './ownTool'
import { faultless, problemsOf } from './problems'
import { filesCopy, publicCopy } from './publicCopy'
import { servePictures } from './pictures'
import { bringingFolder, learning, receiving, takingAlong } from './botSharing'
import { signedOut } from './signedOut'
import { sharedScreen } from './sharedScreen'
import { shareBill } from './sharing'
import { ACCOUNT, connectAccount, pastAccount } from './preparing'
import { PASSWORDS } from './sitesFile'
import { composer, QUIET, say } from './steer'
import { chooseIn, messageOf } from './talk'
import { answeredAloud, filled, holdMic, listening, notingCard, recorded, SPEAKING_VOLUME, takeNotes, TALK, VOICE } from './talking'
import { SHEET } from './madeFile'
import { disconnectTelegram, linkingDiscord, linkingSlack, programOptions } from './regions'

const phone = { width: 390, height: 844 }
const tablet = { width: 1024, height: 768 }
/** A screen seen on each of them, under the name it has there. */
const everySize = [
  { name: '', size: undefined },
  { name: 'tablet-', size: tablet },
  { name: 'celular-', size: phone },
]

type Screen = {
  name: string
  path: string
  size?: { width: number; height: number }
  /** Before the page opens. */
  setup?: (page: Page) => Promise<unknown>
  prepare?: (page: Page) => Promise<void>
  /** A console error that is part of the screen. */
  expected?: RegExp
}

const openChanges = async (page: Page) => {
  await page.getByRole('button', { name: /Ver código|^Mudanças/ }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
}

const write = (text: string) => (page: Page) => page.getByRole('textbox', { name: 'Peça, anote ou pergunte' }).fill(text)

const goUp = async (page: Page) => {
  await page.locator('article').first().waitFor()
  await page.locator('[data-scroller]').hover({ position: { x: 100, y: 100 } })
  // What loads late takes the page back to the end, so one turn of the wheel may not be enough.
  await expect(async () => {
    await page.mouse.wheel(0, -500)
    await expect(page.getByRole('button', { name: /Ir para o fim|espera você/ })).toBeVisible({ timeout: 500 })
  }).toPass()
}

const appears = (role: 'button' | 'dialog' | 'textbox' | 'heading' | 'link', name: string | RegExp) => (page: Page) => expect(page.getByRole(role, { name })).toBeVisible()
const handingIn = async (page: Page) => {
  await page.getByRole('button', { name: 'Entregar', exact: true }).click()
  const window = page.getByRole('dialog')
  await window.getByRole('textbox').fill('Cartaz e lista de materiais')
  await window.locator('input[type=file]').setInputFiles({ name: 'cartaz.pdf', mimeType: 'application/pdf', buffer: Buffer.from('%PDF-1.4') })
  await expect(window.getByText('cartaz.pdf')).toBeVisible()
}
const inTheFolderOfTheTrip = async (page: Page) => page.getByRole('button', { name: /^Viagem/ }).click()
const newConversation = appears('dialog', 'Nova conversa')
const form = appears('textbox', 'Nome')

/** The pictures of the page arrive after what they are on, and a picture of the screen taken first leaves them blank. */
const pictured = (page: Page) => page.waitForFunction(() => [...document.images].every((one) => one.complete))
const entering = (name: string) => async (page: Page) => {
  await appears('button', name)(page)
  await pictured(page)
}
const waitingToEnter = async (page: Page) => {
  await page.getByRole('button', { name: 'Entrar com Google' }).click()
  await expect(page.getByText('Conclua o acesso ao Google na outra aba.')).toBeVisible()
}
const theWholeOfGoogle = async (page: Page) => {
  await page.getByRole('main').getByRole('button').filter({ has: page.getByText('Google', { exact: true }) }).first().click()
  await expect(page.getByRole('heading', { name: 'O que conectar' })).toBeVisible()
}
const readyBots = async (page: Page) => page.getByRole('button', { name: 'Usar Cora' }).scrollIntoViewIfNeeded()

const press = async (page: Page, name: string | RegExp) => page.getByRole('button', { name }).click()


const settingsLoaded = appears('heading', 'Tema')
/** The cards of the care of the server, each in view, and what they open. */
function careScreens(): Screen[] {
  const shown = (name: string, text: string, open?: (card: Locator) => Promise<void>) => async (page: Page) => {
    const card = page.getByRole('region', { name, exact: true })
    await expect(card).toContainText(text)
    await card.evaluate((element) => element.scrollIntoView({ block: 'center' }))
    await open?.(card)
    if (open) await expect(page.getByRole('dialog').last()).toBeVisible()
  }
  const pressed = (name: string | RegExp) => async (card: Locator) => card.getByRole('button', { name }).first().click()
  const views = [
    { name: 'config-espaco', group: 'espaco', prepare: shown('Espaço', '38 de 120 GB') },
    { name: 'config-ferramentas-em-dia', group: 'modelos', prepare: shown('Ferramentas em dia', 'Codex 0.148') },
    { name: 'config-tudo-certo', group: 'certo', prepare: shown('Tudo certo?', '11 coisas em ordem') },
    { name: 'config-outros-apps', group: 'outrosApps', prepare: shown('Outros apps', 'Servidor de casa') },
    { name: 'config-ligacao', group: 'dispositivos', prepare: shown('Conexão com o servidor', '38 ms') },
    { name: 'config-voltar', group: 'backup', prepare: shown('Backup', 'Fazer backup', async (card) => {
      await card.getByRole('button', { name: 'Restaurar', exact: true }).click()
      await card.page().getByRole('button', { name: 'Restaurar no tempo' }).click()
    }) },
    { name: 'config-conserto', group: 'certo', prepare: shown('Tudo certo?', '11 coisas', pressed('Consertar')) },
    { name: 'config-app-pediu', group: 'outrosApps', prepare: shown('Outros apps', 'Editor', pressed(/^Editor do trabalho/)) },
    { name: 'config-app-novo', group: 'outrosApps', prepare: shown('Outros apps', 'Editor', pressed('Dar acesso a um app')) },
  ]
  return views.flatMap(({ name, group, prepare }) => {
    const path = `/?scene=still#/configuracoes/${group}`
    const shot = { prepare, setup: atCareHour }
    return [
      { ...shot, name, path },
      { ...shot, name: `tablet-${name}`, path, size: tablet },
      { ...shot, name: `celular-${name}`, path, size: phone },
    ]
  })
}

/** Everything of the server in one place, what it opens and what it says of a restart (748 to 753, 556 and 557). */
function serverScreens(): Screen[] {
  const settings = '/?scene=still&called=Casa#/configuracoes/tudo'
  const server = async (page: Page) => {
    const card = page.getByRole('region', { name: 'Casa' })
    await expect(card).toContainText('82 GB livres')
    await card.evaluate((element) => element.scrollIntoView({ block: 'center' }))
    return card
  }
  const opened = (button: string, shows: string) => async (page: Page) => {
    await (await server(page)).getByRole('button', { name: button }).click()
    await expect(page.getByRole('dialog').last()).toContainText(shows)
  }
  const removing = async (page: Page) => {
    await opened('Remover o servidor', 'Não é possível desfazer')(page)
    await page.getByRole('textbox', { name: 'Digite Casa para confirmar' }).fill('Casa')
    await page.getByRole('dialog').getByRole('button', { name: 'Remover', exact: true }).click()
    await expect(page.getByRole('dialog', { name: 'Removendo Casa' })).toContainText('Baixe o backup')
  }
  const paused = async (page: Page) => {
    await (await server(page)).getByRole('switch', { name: 'Bots em execução' }).uncheck()
    await page.evaluate(() => (location.hash = '#/conversa/pix'))
    await expect(page.getByText('Os bots estão em pausa')).toBeVisible()
  }
  const said = (text: string) => (page: Page) => expect(page.getByText(text)).toBeVisible()
  return everySize.flatMap(({ name: prefix, size }) =>
    [
      { name: 'f748-cartao', path: settings, prepare: async (page: Page) => void (await server(page)) },
      { name: 'f751-consertar', path: settings, prepare: opened('Consertar', 'Conta do Codex') },
      { name: 'f752-aconteceu', path: settings, prepare: opened('O que aconteceu', 'Falta de energia') },
      { name: 'f753-remover', path: settings, prepare: opened('Remover o servidor', 'Não é possível desfazer') },
      { name: 'f753-removendo', path: settings, prepare: removing },
      { name: 'f749-pausados', path: settings, prepare: paused },
      { name: 'f556-aviso', path: '/?scene=still&called=Casa&restart=soon#/', prepare: said('Atualização em 2 min') },
      { name: 'f557-fora', path: '/?scene=offline&called=Casa&restart=soon#/', prepare: said('O servidor está sendo atualizado') },
      { name: 'f557-voltou', path: '/?scene=still&called=Casa&restart=back#/', prepare: said('Falta de energia') },
    ].map((screen): Screen => ({ ...screen, name: `${prefix}${screen.name}`, size, setup: atCareHour })),
  )
}

/** The card of the addresses in each state, and what it opens. */
function anywhereScreens(): Screen[] {
  const at = (places: string) => `/?scene=still${places}#/configuracoes/lugar`
  const theirs = (places: string) => `/?scene=still${places}#/configuracoes/servidores`
  const card = (page: Page) => page.getByRole('region', { name: 'Acesso de qualquer lugar' })
  const says = (text: string) => (page: Page) => expect(card(page)).toContainText(text)
  const loaded = says('Neste computador')
  const press = (name: string) => async (page: Page) => {
    await card(page).getByRole('button', { name, exact: true }).click()
    await expect(page.getByRole('dialog').last()).toBeVisible()
  }
  // The one kept from before is on the card of the servers.
  const kept = (page: Page) => expect(page.getByRole('region', { name: 'Seus servidores' })).toContainText('Loja')
  const team = async (page: Page) => {
    await page.getByRole('button', { name: 'Mais', exact: true }).click()
    await page.getByRole('button', { name: 'Enviar a equipe' }).click()
    await appears('dialog', 'Quem vai no arquivo?')(page)
  }
  // The servers of the account, and what is done with them.
  const servers = (page: Page) => page.getByRole('region', { name: 'Seus servidores' })
  const listed = async (page: Page) => {
    await expect(servers(page)).toContainText('Loja')
    await servers(page).scrollIntoViewIfNeeded()
  }
  const opens = (button: string, shows: string) => async (page: Page) => {
    await listed(page)
    await servers(page).getByRole('button', { name: button, exact: true }).click()
    await expect(page.getByRole('dialog').last()).toContainText(shows)
  }
  const moved = async (page: Page) => {
    await opens('Mudar de máquina', 'Vazio, com')(page)
    await page.getByRole('dialog').getByRole('button', { name: 'Mudar', exact: true }).click()
    await expect(servers(page)).toContainText('Tudo está em Loja')
  }
  const sent = '/?scene=still#/agentes/dora'
  return [
    { name: 'config-servidores', path: theirs('&places=linked'), prepare: kept },
    { name: 'celular-config-servidores', path: theirs('&places=linked'), size: phone, prepare: kept },
    ...[
      { name: 'f756-servidores', prepare: listed },
      { name: 'f754-mudar', prepare: opens('Mudar de máquina', 'Vazio, com') },
      { name: 'f754-mudado', prepare: moved },
      { name: 'f554-linha', prepare: opens('Colocar num servidor novo', 'Vale uma vez') },
    ].map((screen) => ({ ...screen, path: theirs('&places=several') })).flatMap((screen) => [screen, { ...screen, name: `celular-${screen.name}`, size: phone }]),
    { name: 'mandar-time', path: sent, prepare: team },
    { name: 'celular-mandar-time', path: sent, size: phone, prepare: team },
    { name: 'config-lugar', path: at(''), prepare: loaded },
    ...[
      { name: 'config-acesso-conta', path: at('&places=account'), prepare: says('Com ela você abre') },
      { name: 'config-acesso-conta-ligada', path: at('&places=linked'), prepare: says('Chrome · Android') },
      { name: 'config-acesso-conta-parada', path: at('&places=offline'), prepare: says('Sem internet') },
      {
        name: 'config-acesso-conta-sem-internet',
        path: at('&places=unreached'),
        prepare: async (page: Page) => {
          await card(page).getByRole('button', { name: 'Entrar', exact: true }).click()
          await says('Sem internet')(page)
        },
      },
      { name: 'config-acesso-conta-ligar-de-fora', path: at('&places=away'), prepare: press('Entrar') },
      { name: 'config-acesso-conta-internet', path: at('&places=lending'), prepare: says('usam a internet daqui') },
      {
        name: 'config-acesso-conta-internet-ligada',
        path: at('&places=lending'),
        prepare: async (page: Page) => {
          await card(page).getByRole('switch').click()
          await says('Servidor')(page)
        },
      },
      {
        name: 'perfil-internet-de-casa',
        path: '/?scene=nearby&places=lending#/configuracoes/senhas',
        prepare: async (page: Page) => {
          await profileOpened(page)
          await page.getByRole('combobox', { name: 'Usar a internet de' }).selectOption('casa')
        },
      },
      { name: 'navegador-casa-parada', path: '/?scene=still&places=lending#/navegador/pix', prepare: (page: Page) => expect(page.getByText('A internet de Casa não responde')).toBeVisible() },
      { name: 'primeira-conta', path: '/?scene=first&places=account#/', prepare: appears('heading', 'Entre na sua conta') },
      { name: 'primeira-conta-sem-internet', path: '/?scene=first&places=unreached#/', prepare: async (page: Page) => {
        await page.getByRole('button', { name: 'Entrar', exact: true }).click()
        await expect(page.getByRole('button', { name: 'Agora não' })).toBeVisible()
      } },
      { name: 'acesso-conta-entrou', path: '/?scene=still&places=entered#/', prepare: async (page: Page) => expect(page.getByText('Celular Android entrou')).toBeVisible() },
      { name: 'acesso-conta-chegada', path: '/?scene=still&places=arrival#/', prepare: appears('dialog', 'É você entrando?') },
    ].flatMap((screen) => [screen, { ...screen, name: `celular-${screen.name}`, size: phone }]),
  ]
}

const peopleLoaded = appears('heading', 'Quem tem acesso')
const severalLink = async (page: Page) => {
  await page.getByRole('radio', { name: 'Várias' }).check()
  await press(page, 'Criar link')
  await expect(page.getByRole('button', { name: 'Copiar', exact: true })).toBeVisible()
}
const roleOpened = async (page: Page) => {
  await press(page, /^Filhos/)
  await expect(page.getByRole('dialog', { name: 'Filhos' })).toBeVisible()
}
const house = '/?scene=house#/configuracoes/pessoas'
const inviting = async (page: Page) => {
  await page.getByRole('textbox', { name: 'Nome ou e-mail' }).fill('rita@exemplo.com')
  await press(page, 'Criar convite')
  await expect(page.getByText('Nada é enviado')).toBeVisible()
}
const joining = async (page: Page) => page.getByRole('textbox', { name: 'Nome' }).fill('Bia')
const people = '/?scene=still#/configuracoes/pessoas'

const usageLoaded = appears('heading', 'Por dia')
const usageListed = async (page: Page) => expect(page.getByRole('listitem').filter({ hasText: 'Nina' })).toBeVisible()

const pageLoaded = appears('heading', 'Como o pagamento funciona')

const suggestionLoaded = appears('heading', 'Ivo sugere uma melhoria')

const correctingFromAnswer = async (page: Page) => {
  await press(page, 'Lembrou de 2 coisas')
  await press(page, 'Corrigir ou esquecer: Busca o Théo às 12:00 nas quintas')
  await page.getByRole('button', { name: 'Corrigir', exact: true }).click()
  await expect(page.getByRole('textbox', { name: 'O que é certo' })).toBeVisible()
}

const keepingExample = async (page: Page) => {
  await press(page, 'Opções da mensagem')
  await press(page, 'Guardar como exemplo')
  await expect(page.getByRole('combobox', { name: 'Habilidade' })).toBeVisible()
}

const attachments = async (page: Page) => page.getByRole('button', { name: 'Juntar arquivo' }).scrollIntoViewIfNeeded()

const examplesShown = async (page: Page) => page.getByText('Salve a partir da resposta de um bot, em “Mais”.').scrollIntoViewIfNeeded()

const proving = async (page: Page) => {
  await press(page, 'Testar antes')
  await expect(page.getByText('Exemplo 1 de 2')).toBeVisible()
}

const importing = async (page: Page) => {
  await press(page, 'Importar skills')
  await press(page, 'Procurar')
  await expect(page.getByRole('checkbox', { name: /Revisar mudança/ })).toBeChecked()
}

const savingGroup = async (page: Page) => {
  await saveGroup(page, 'Time do site')
  await expect(page.getByRole('button', { name: 'Time do site' })).toBeVisible()
}

const keepingFolders = async (page: Page) => {
  await makeFolder(page, 'Site')
  await expect(page.getByText('Site', { exact: true })).toBeVisible()
}

const runningFlow = async (page: Page) => {
  await press(page, 'Executar agora')
  const asking = page.getByRole('dialog', { name: 'Executar agora' })
  await asking.getByRole('textbox', { name: 'O que você quer pedir' }).fill('Publicar a correção do Pix')
  await asking.getByRole('button', { name: 'Começar' }).click()
  await expect(asking).toHaveCount(0)
}

const followingFlow = async (page: Page) => {
  await runningFlow(page)
  await expect(page.getByRole('button', { name: 'Parar o fluxo' })).toBeVisible()
}

const searching = async (page: Page) => {
  await press(page, 'Buscar')
  await page.getByRole('combobox', { name: 'Buscar nas conversas' }).fill('cobranca')
  await expect(page.getByRole('option').first()).toBeVisible()
}

/** The page of an app of the person is loaded once its own words are on screen. */
const appLoaded = (app: string) => (page: Page) =>
  expect(page.getByText(app === 'dinheiro' ? 'A vencer' : app === 'saude' ? 'Como você se sentiu' : 'Mala para Recife').first()).toBeVisible()

const noting = async (page: Page) => {
  await appLoaded('listas')(page)
  if ((page.viewportSize()?.width ?? 0) < 500) await press(page, 'Anotar')
  else await page.keyboard.press('n')
  await page.getByRole('dialog').getByRole('textbox').fill('paguei 180 de combustível ontem')
}

const lastDay = async (page: Page) => {
  await page.getByRole('button', { name: /^Losartana 1 comprimido/ }).click()
  await page.getByRole('dialog').getByLabel('Até quando').fill('2099-01-10')
}

/** On a phone the steps are closed until touched. */
const timeShown = async (page: Page) => {
  await page.getByRole('button', { name: 'Processado em' }).click()
  await expect(page.getByText(/^Levou /)).toBeVisible()
}

/** Fills the form of an account kept elsewhere, until the heading says it is linked. */
const linking = (heading: string) => async (page: Page) => {
  await page.getByLabel('Seu e-mail').fill('marina@exemplo.com')
  await page.getByLabel('Senha de aplicativo').fill('senha-do-app')
  await page.getByRole('button', { name: 'Conectar', exact: true }).click()
  await expect(page.getByRole('heading', { name: heading })).toBeVisible()
}

/** On a phone the rules are below the fold of the form. */
const rulesShown = async (page: Page) => page.getByText('Depois desse dia ela para sozinha.').scrollIntoViewIfNeeded()

const waitsShown = async (page: Page) => page.getByRole('button', { name: /^Cancelar Contar/ }).scrollIntoViewIfNeeded()

const opening = (button: string | RegExp) => async (page: Page) => {
  await press(page, button)
  await expect(page.getByRole('dialog')).toBeVisible()
}

/** A service only looked at, as far as `seen` shows: chosen, and with its key when one is given. */
const looking = (seen: string, service?: RegExp, key?: string) => async (page: Page) => {
  await press(page, 'Adicionar o seu')
  const dialog = page.getByRole('dialog')
  await dialog.getByRole('radio', { name: 'Só consultar' }).check()
  if (service) await dialog.getByRole('button', { name: service }).click()
  if (key) {
    await dialog.getByLabel('Chave', { exact: true }).fill(key)
    await press(page, 'Salvar')
  }
  await expect(dialog.getByText(seen)).toBeVisible()
}

/** The ready things as their drawing has them: one of the bots the person already has. */
const readyPut = async (page: Page) => {
  await press(page, 'Adicionar Estudo')
  await press(page, 'Aceitar')
  await expect(page.getByRole('textbox', { name: 'Nome' })).toBeAttached()
  await page.evaluate(() => (location.hash = '#/prontos/bots'))
  await expect(page.getByText('Você já tem')).toBeVisible()
}

const picking = opening('Adicionar outra ferramenta')
const consenting = async (page: Page) => {
  await picking(page)
  await page.getByRole('dialog').getByRole('button', { name: 'Instalar' }).first().click()
  await expect(page.getByRole('dialog', { name: 'Instalar o Kimi Code?' })).toBeVisible()
}
const installing = async (page: Page) => {
  await consenting(page)
  await page.getByRole('dialog').getByRole('button', { name: 'Instalar' }).click()
  await expect(page.locator('[aria-current="step"]')).toContainText('Conferir')
}
const tried = async (page: Page) => {
  await tryOwnTool(page, 'Assistente da loja', '/opt/loja/assistente --acp')
}
/** The card of what is watched, brought into view under the routines. */
const watchesShown = async (page: Page) => {
  await page.getByRole('region', { name: 'Monitoramento' }).scrollIntoViewIfNeeded()
  await expect(page.getByText('Página da escola. Nada mudou')).toBeVisible()
}
const newsShown = async (page: Page) => {
  await expect(page.getByText('A passagem caiu para R$ 534')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Abrir', exact: true })).toBeVisible()
}
const comparisonFile = async (page: Page) => {
  await atDrawingHour(page)
  await page.route('**/files/pousadas', (route) => route.fulfill({ contentType: 'text/csv', body: '"Pousada","Preço"\n"Pousada do Sol","R$ 370"\n' }))
}
const comparisonOpened = async (page: Page) => {
  await press(page, 'Abrir')
  await expect(page.getByRole('cell', { name: 'Pousada do Sol' })).toBeVisible()
}
const watching = async (page: Page) => {
  await press(page, 'Monitorar algo')
  await expect(page.getByRole('textbox', { name: 'Endereço da página' })).toBeVisible()
}

/** The app of what is known, once the list and the question beside it are on screen. */
const aboutLoaded = async (page: Page) => {
  // A phone has the sentence a second time, at the head of the sheet of what can be done with it.
  await expect(page.getByText('Mora em Recife', { exact: true }).first()).toBeVisible()
  await expect(page.getByRole('heading', { name: 'Posso registrar isto?' })).toBeVisible()
}
const rowMenu = (text: string) => async (page: Page) => {
  await aboutLoaded(page)
  await press(page, `Corrigir ou esquecer: ${text}`)
}
const correcting = async (page: Page) => {
  await rowMenu('Mora em Recife')(page)
  await page.getByRole('button', { name: 'Corrigir', exact: true }).click()
  await expect(page.getByRole('dialog', { name: 'Corrigir' })).toBeVisible()
}
const pasting = async (page: Page) => {
  await aboutLoaded(page)
  await press(page, 'Trazer de outro lugar')
  await page.getByRole('textbox', { name: 'Cole o texto' }).fill('Tem um cachorro, o Bento\nEstuda à noite\nGosta de textos longos\nO carro é um Fit 2019')
}
const reviewing = async (page: Page) => {
  await pasting(page)
  await page.getByRole('button', { name: 'Ler', exact: true }).click()
  await expect(page.getByRole('dialog', { name: 'O que veio' })).toBeVisible()
}
const kept = (text: string) => (page: Page) => expect(page.getByText(text, { exact: true })).toBeVisible()
const unkept = async (page: Page) => {
  await page.getByRole('button', { name: 'Começar uma' }).click()
  await say(page, 'Que presente surpresa posso dar para o Caio?')
  await expect(page.locator('article')).toHaveCount(2)
  await expect(page.locator('.caret')).toHaveCount(0)
}

const signingIn = async (page: Page) => {
  await press(page, 'Entrar: Agenda')
  await expect(page.getByRole('dialog')).toContainText('contas.example.com')
}

const adjustmentsLoaded = async (page: Page) => expect(page.getByRole('button', { name: 'Abrir: Conta de e-mail' })).toBeVisible()

const changingLoaded = async (page: Page) => expect(page.getByRole('region', { name: 'Modo férias' })).toBeVisible()
const seekingSetting = async (page: Page) => {
  await page.keyboard.press('ControlOrMeta+k')
  await page.getByRole('combobox', { name: 'Buscar nas conversas' }).fill('letra')
  await expect(page.getByRole('button', { name: 'Mudar: Letras: grandes' })).toBeVisible()
}

const callInDialog = async (page: Page) => {
  await page.getByRole('textbox', { name: 'O que você precisa' }).fill('Avisar o cliente um dia antes da consulta, @')
}

/** Why one agent answered, something another read in the middle of its answer, and the choice. */
const steering = async (page: Page) => {
  await say(page, 'pode revisar isso?')
  await expect(page.getByText('Ivo respondeu porque o pedido combina com “Revisa e testa”')).toBeVisible()
  await say(page, '@Nina, explica')
  await expect(page.getByRole('heading', { name: 'Nina' })).toBeVisible()
  await say(page, 'olha também o reembolso')
  await expect(page.getByText('Nina leu')).toBeVisible()
  await composer(page).fill('e o teste')
}

const projects = async (page: Page) => {
  await press(page, /agenda-facil/)
  await expect(page.getByRole('button', { name: /Abrir outra pasta/ })).toBeVisible()
}

const folder = async (page: Page) => {
  await projects(page)
  await press(page, /Abrir outra pasta/)
  await expect(page.getByRole('option')).toHaveCount(4)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
}

const emptyProject = async (page: Page) => {
  await projects(page)
  await press(page, /site-pessoal/)
  await expect(page.getByRole('heading', { level: 1, name: /site-pessoal/ })).toBeVisible()
}

const removing = async (page: Page) => {
  await press(page, /^Apagar/)
  await expect(page.getByRole('dialog')).toBeVisible()
}

const telegram = async (page: Page) => {
  await page.getByRole('button', { name: /^Telegram/ }).click()
  await expect(page.getByRole('dialog', { name: 'Telegram' })).toBeVisible()
}

/** The dialog of a server our bot is offered to, its old bot gone. */
const oneTouch = async (page: Page) => {
  await page.getByRole('switch', { name: 'Modo avançado' }).uncheck()
  await page.goto('/?scene=ties#/configuracoes/avisos')
  await disconnectTelegram(page)
}

const linkingBot = async (page: Page) => {
  await oneTouch(page)
  const form = page.getByRole('dialog', { name: 'Telegram' })
  await form.getByRole('button', { name: 'Conectar o Telegram' }).click()
  await expect(form.getByRole('link', { name: 'Conectar o Telegram' })).toBeVisible()
}

/** Its dialog once the number is linked, with what is to be typed at the service. */
const linkingNumber = async (page: Page) => {
  await opening(/^WhatsApp/)(page)
  const form = page.getByRole('dialog', { name: 'WhatsApp' })
  for (const label of ['Identificação do número', 'Chave de acesso', 'Chave secreta do aplicativo']) await form.getByLabel(label).fill('100000000000001')
  await page.keyboard.press('Enter')
  await expect(form).toContainText('Pronto')
}

const newAddress = async (page: Page) => {
  await opening('Criar novo endereço')(page)
  await page.getByRole('dialog').getByRole('button', { name: 'Criar novo endereço' }).click()
  await expect(page.getByText('demo-secret').first()).toBeVisible()
}

const handoffsListed = appears('heading', 'Trabalho repassado hoje')

const chartLoaded = async (page: Page) => expect(page.getByRole('switch', { name: /Repassa trabalho/ })).toBeChecked()

const proposing = async (page: Page) => {
  await opening('Montar uma equipe')(page)
  await page.getByRole('textbox', { name: 'O que a equipe precisa fazer' }).fill('Cuidar do pagamento')
  await press(page, 'Propor equipe')
  await expect(page.getByRole('button', { name: 'Criar 2 bots' })).toBeVisible()
}

const moreMenu = async (page: Page) => {
  await press(page, 'Mais opções')
  await expect(page.getByRole('button', { name: 'Apagar conversa' })).toBeVisible()
}

const fromMore = (item: string | RegExp) => async (page: Page) => {
  await moreMenu(page)
  await press(page, item)
  await expect(page.getByRole('dialog')).toBeVisible()
}

/** What the menu of a conversation leads to. */
const conversationMenu = (prefix: string, size?: Screen['size']): Screen[] =>
  [
    { name: 'mais', prepare: moreMenu },
    { name: 'mais-nome', prepare: fromMore('Mudar o nome') },
    { name: 'mais-apagar', prepare: fromMore('Apagar conversa') },
    // With room to spare, the attachments are beside the conversation.
    ...(size ? [{ name: 'mais-anexos', prepare: fromMore(/^Anexos/) }] : []),
  ].map((screen) => ({ ...screen, name: `${prefix}${screen.name}`, path: '/?scene=still#/conversa/pix', size }))

const terminal = async (page: Page) => {
  await openPanel(page, 'Terminal')
  await expect(page.locator('.xterm-rows')).toContainText('38 passed')
}

const preview = async (page: Page) => {
  await openPanel(page, 'Prévia do app')
  await page.getByRole('button', { name: 'Agenda Fácil' }).click()
  await expect(page.locator('iframe').contentFrame().getByRole('heading')).toBeVisible()
}

/** The panels of a conversation: beside it on a computer and a tablet, screens of their own on a phone. */
const panels = (prefix: string, size?: Screen['size']): Screen[] =>
  [
    { name: 'terminal', prepare: terminal },
    { name: 'previa', setup: demoApp, prepare: preview },
    ...(size?.width === phone.width
      ? []
      : [{ name: 'terminal-previa', setup: demoApp, prepare: (page: Page) => terminal(page).then(() => preview(page)) }]),
  ].map((screen) => ({ ...screen, name: `${prefix}${screen.name}`, path: '/?scene=still#/conversa/pix', size }))

const takeOver = async (page: Page) => {
  await press(page, 'Assumir')
  await expect(page.getByRole('status').filter({ hasText: 'Você está no controle' })).toBeVisible()
  // The banner takes some of the room, so another picture comes.
  await pictureFillsRoom(page)
}

const watched = async (page: Page) => {
  await appears('heading', 'O que Nina fez')(page)
  await pictureFillsRoom(page)
}

/** A phone has the page over the whole screen, and what was beside it behind a button. */
const watchedOnPhone = async (page: Page) => {
  await appears('button', 'Como usar')(page)
  await pictureFillsRoom(page)
}

const pressed =
  (...names: (string | RegExp)[]) =>
  async (page: Page) => {
    for (const name of names) await press(page, name)
  }

const teaching = async (page: Page) => {
  await press(page, 'Ensinar demonstrando')
  await expect(page.getByRole('region', { name: 'Demonstre para Nina' })).toBeVisible()
}

const repeating = async (page: Page) => {
  await press(page, 'Repetir Baixar a conta de luz')
  await expect(page.getByRole('region', { name: 'Baixar a conta de luz' })).toBeVisible()
}

/** Apart from the account of the same word, which the side of the screen lists. */
const workProfile = (page: Page) => page.getByRole('region', { name: 'Navegador dos bots' }).getByRole('button', { name: /Trabalho/ })

const profileOpened = async (page: Page) => {
  await workProfile(page).click()
  await expect(page.getByRole('dialog', { name: 'Trabalho' })).toBeVisible()
}

/** Offered only where a screen can be shared, which a phone does not. */
const piece: Screen = {
  name: 'recorte',
  path: '/?scene=still#/conversa/pix',
  setup: (page) => page.addInitScript(sharedScreen, false),
  prepare: async (page) => {
    await page.getByRole('button', { name: 'Anexar arquivo' }).first().click()
    await page.getByRole('button', { name: 'Pedaço da tela' }).click()
    await expect(page.getByRole('dialog', { name: 'Mostrar um pedaço da tela' }).getByRole('button', { name: 'Usar' })).toBeEnabled()
  },
}

const browsing = (prefix: string, size?: Screen['size']): Screen[] => {
  const onPhone = size?.width === phone.width
  const own: Screen[] = [
    { name: 'navegador', path: '', prepare: onPhone ? watchedOnPhone : watched },
    { name: 'navegador-assumido', path: '', prepare: takeOver },
    ...(onPhone
      ? [
          { name: 'navegador-abas', path: '', prepare: pressed('Assumir', '2 abas') },
          { name: 'navegador-como-usar', path: '', prepare: pressed('Como usar') },
          { name: 'navegador-mais', path: '', prepare: pressed('Mais') },
        ]
      : [
          { name: 'navegador-abas', path: '', prepare: pressed('2 abas') },
          { name: 'navegador-ensinando', path: '', prepare: teaching },
          { name: 'navegador-repetindo', path: '', prepare: repeating },
        ]),
  ].map((screen) => ({ ...screen, path: '/?scene=still#/navegador/pix' }))
  const nearby: Screen[] = [
    // Its buttons come after the card, with their own code.
    { name: 'localizacao', path: '/?scene=nearby#/conversa/farmacia', prepare: (page) => expect(page.getByRole('button', { name: 'Só desta vez' })).toBeVisible() },
    // Far down the page of the passwords.
    { name: 'perfis', path: '/?scene=nearby#/configuracoes/senhas', prepare: (page) => workProfile(page).scrollIntoViewIfNeeded() },
    { name: 'perfil', path: '/?scene=nearby#/configuracoes/senhas', prepare: profileOpened },
  ]
  return [...own, ...nearby, ...(onPhone ? [] : [piece])].map((screen) => ({ ...screen, name: `${prefix}${screen.name}`, size }))
}

const limitsWindow = async (page: Page) => {
  await press(page, 'Limites das contas')
  await expect(page.getByRole('region', { name: 'Gemini' })).toBeVisible()
}

const limitsEnd = async (page: Page) => page.getByRole('button', { name: 'Adicionar conta' }).scrollIntoViewIfNeeded()

const sourcesShown = async (page: Page) => page.getByRole('heading', { name: 'De onde veio' }).scrollIntoViewIfNeeded()

/** The hour of the drawings of the limits. */
const limitsDay = (page: Page) => page.clock.setFixedTime(new Date('2026-12-22T14:33:00-03:00'))

/** The browser logs the answer that asks for the code. */
const REFUSED_SESSION = /status of 401/

/** The step the drawing of the flows has open. */
const choosingLastStep = async (page: Page) => {
  await page.getByRole('button', { name: /Pôr na agenda/ }).click()
  await expect(page.getByRole('textbox', { name: /O que fazer/ })).toBeVisible()
}

const choosingJoinedStep = async (page: Page) => {
  await page.getByRole('button', { name: /Conferir a conta/ }).click()
  await expect(page.getByRole('textbox', { name: /O que fazer/ })).toBeVisible()
}

const choosingStart = async (page: Page) => {
  await page.getByRole('button', { name: /^Como começa/ }).click()
  await expect(page.getByRole('dialog', { name: 'Como começa' })).toBeVisible()
}

const editingForm = async (page: Page) => {
  await choosingStart(page)
  await page.getByRole('button', { name: /Alguém preenche um formulário/ }).click()
  await expect(page.getByRole('dialog', { name: /^Pedido de bolo/ })).toBeVisible()
}

const askingForEach = async (page: Page) => {
  await press(page, 'Executar agora')
  await press(page, 'Para cada item')
  await expect(page.getByRole('dialog', { name: 'Fazer para cada item' })).toContainText('Tabela de Dora')
}

const joinedRequests = (page: Page) => expect(page.getByRole('group', { name: '3 solicitações aguardam você' })).toBeVisible()

/** A screen as drawn, on a computer, a tablet and a phone. */
const atEverySize = (screen: Screen): Screen[] => [
  { ...screen, setup: atDrawingHour },
  { ...screen, name: `tablet-${screen.name}`, size: tablet, setup: atDrawingHour },
  { ...screen, name: `celular-${screen.name}`, size: phone, setup: atDrawingHour },
]

/** Brings a card further down the page into the picture. */
const showing = (heading: string) => (page: Page) => page.getByRole('heading', { name: heading }).scrollIntoViewIfNeeded()

const writtenRoutine = async (page: Page) => {
  const sentence = page.getByRole('textbox', { name: 'O que você quer' })
  await sentence.fill('toda sexta me informe quanto gastei')
  await sentence.press('Enter')
  await expect(page.getByText('Toda sexta, às 18:00')).toBeVisible()
}

/** Trust by subject, what the bots did and the sentence that fills a form, beside their drawings. */
function trustScreens(): Screen[] {
  return [
    { name: 'confianca', path: '/?scene=day#/agentes/ivo', prepare: showing('O que faz sem perguntar') },
    { name: 'confianca-fizeram', path: '/?scene=day#/configuracoes/permissoes', prepare: showing('O que fizeram') },
    { name: 'confianca-escrever', path: '/?scene=day#/rotinas/nova', prepare: writtenRoutine },
  ].flatMap(atEverySize)
}

/** What the bots ask, by the pieces of its board: several at once, the held button, the no with its
 * reason, the answered ones and what stands without asking. */
function requestScreens(): Screen[] {
  let server: Server
  let greeted: Promise<unknown>
  // No chat is tied in the demo: the server imitated has the code to show, in place of the drawn hour.
  const coded: Screen = {
    name: 'f451-codigo',
    path: '/',
    // Greeted as the page connects, which is what puts the screen up.
    setup: async (page: Page) => {
      server = await Server.on(page)
      greeted = server.welcome({ ...workspace, requests: [{ conversationId: 'c1', projectId: 'loja', title: 'Viagem', messageId: 'r1', agentId: 'nina', at: Date.now(), approval: { id: 'publicar', kind: 'tool', target: 'Publicar a página do bazar', expiresAt: Date.now() + 600_000, weight: 'hold', coded: true } }] })
    },
    prepare: async (page: Page) => {
      await greeted
      await server.reply('home', { home: { callsMe: '', ready: [], coming: [] } })
      await press(page, 'Mostrar o código')
      await server.reply('answerCode', { answerCode: { code: { code: '482913', expiresAt: Date.now() + 300_000 } } })
      await expect(page.getByText('482 913')).toBeVisible()
    },
  }
  const paid = (page: Page) => expect(page.getByRole('button', { name: 'Segure para pagar' })).toBeVisible()
  const drawn: Screen[] = [
    { name: 'f443-grupo', path: '/?scene=asks', prepare: paid },
    {
      name: 'f445-segurando',
      path: '/?scene=asks',
      prepare: async (page: Page) => {
        await paid(page)
        // The second of the hold never ends, so the picture is of it filling. A faked clock would
        // jump from the hour of the drawings, move the cards and take the button from the pointer.
        await page.evaluate(() => {
          const wait = window.setTimeout.bind(window)
          Object.assign(window, { setTimeout: (run: () => void, ms?: number) => (ms === 1000 ? 0 : wait(run, ms)) })
        })
        await page.getByRole('button', { name: 'Segure para pagar' }).hover()
        await page.mouse.down()
        await expect(page.getByText('Pagando…')).toBeVisible()
      },
    },
    {
      name: 'f444-motivo',
      path: '/?scene=still#/conversa/pix',
      prepare: async (page: Page) => {
        await press(page, 'Informar o motivo da recusa')
        await page.getByRole('radio', { name: 'Está errado' }).check()
        await page.getByRole('textbox', { name: 'motivo' }).fill('O nome da professora é Clara')
      },
    },
    { name: 'f446-curto', path: '/?scene=asks#/conversa/escola', prepare: joinedRequests },
    { name: 'f449-confianca', path: '/?scene=still#/configuracoes/confianca', prepare: showing('Sempre permitido') },
  ]
  return [...drawn.flatMap(atEverySize), ...atEverySize(coded).map((one) => ({ ...one, setup: coded.setup }))]
}

/** Paying alone, as its drawing has it: the row off and on, its dialog and what comes after a purchase. */
function payingScreens(): Screen[] {
  const path = '/?scene=paid#/agentes/rui'
  const row = async (page: Page) => {
    await expect(trustCard(page).getByText('Desativado. Pagar é sempre com você')).toBeVisible()
    await trustCard(page).getByText('Pagar sozinho', { exact: true }).scrollIntoViewIfNeeded()
  }
  const on = async (page: Page) => {
    await row(page)
    await fillPaying(page)
    await payDialog(page).getByRole('button', { name: 'Salvar' }).click()
    await expect(trustCard(page).getByRole('switch', { name: 'Pagar sozinho' })).toBeChecked()
  }
  return [
    { name: 'pagar-desligado', path, prepare: row },
    { name: 'pagar-janela', path, prepare: fillPaying },
    { name: 'pagar-ligado', path, prepare: on },
    { name: 'pagar-conversa', path: '/?scene=paid#/conversa/racao', prepare: async (page: Page) => expect(receipt(page)).toBeVisible() },
    { name: 'pagar-fizeram', path: '/?scene=paid#/configuracoes/permissoes', prepare: showing('O que fizeram') },
  ].flatMap(atEverySize)
}

const agendaLoaded = async (page: Page) => expect(page.getByRole('button', { name: /Dentista/ })).toBeVisible()
const mailLoaded = async (page: Page) => expect(page.getByRole('link', { name: 'Correios', exact: true })).toBeVisible()

const newRule = async (page: Page) => {
  await press(page, 'Todas')
  await press(page, 'Regras de separar')
  await press(page, 'Nova regra')
  const form = page.getByRole('dialog', { name: 'Nova regra' })
  await form.getByLabel('Quando vier de').fill('escola')
  await form.getByLabel('Com a palavra').focus()
  await expect(form.getByText('dos últimos 30 dias')).toBeVisible()
}

const inviteToDentist = async (page: Page) => {
  await press(page, /Dentista/)
  await press(page, 'Convidar')
  await expect(page.getByRole('dialog', { name: 'Convidar' }).getByRole('button', { name: 'Enviar convite' })).toBeVisible()
}

/** The sheet, its card and the last button, as the drawing of the deliveries has them. */
function bookingScreens(): Screen[] {
  const path = '/?scene=booking#/conversa/recife'
  const asked = (page: Page) => expect(page.getByRole('button', { name: 'Não reservar' })).toBeVisible()
  const sheet = async (page: Page) => {
    await asked(page)
    await page.route('**/files/pousadas?read=1', (route) => route.fulfill(SHEET))
    await press(page, 'Abrir')
    await expect(page.getByRole('cell', { name: 'Pousada do Sol' })).toBeVisible()
  }
  const seeing = async (page: Page) => {
    await asked(page)
    await press(page, 'Ver a página')
    await expect(page.getByRole('dialog', { name: 'A página' })).toContainText('Não há foto')
  }
  return (
    [
      { name: 'entregas', path, prepare: asked },
      { name: 'entregas-arquivo', path, prepare: sheet },
      { name: 'entregas-pagina', path, prepare: seeing },
    ] satisfies Screen[]
  ).flatMap(atEverySize)
}

/** The copy kept elsewhere, the windows it opens and the other new pieces, on a computer and a phone. */
function elsewhereScreens(): Screen[] {
  const at = (state: string) => `/?scene=still${state}#/configuracoes/fora`
  const card = (page: Page) => page.getByRole('region', { name: 'Backup externo' })
  // `over`: the window on top, where what is opened leaves more than one.
  const shown = (text: string, open?: (page: Page) => Promise<void>, over?: string) => async (page: Page) => {
    await expect(card(page)).toContainText(text)
    await card(page).evaluate((element) => element.scrollIntoView({ block: 'center' }))
    await open?.(page)
    if (open) await expect(page.getByRole('dialog', { name: over }).last()).toBeVisible()
  }
  const turnOn = (page: Page) => card(page).getByRole('switch').click()
  const chooseBucket = async (page: Page) => void (await card(page).getByLabel('Onde').selectOption('bucket'))
  const newKey = async (page: Page) => {
    await chooseBucket(page)
    await expect(page.getByRole('checkbox', { name: 'Guardei a chave' })).toBeInViewport()
  }
  const showKey = (page: Page) => press(page, 'Ver a chave dos backups')
  const confirmServer = async (page: Page) => {
    await press(page, 'Mudar o destino')
    await press(page, 'Salvar')
    await press(page, 'Confirmar este servidor')
  }
  const views = [
    { name: 'fora', state: '', prepare: shown('Último backup') },
    { name: 'fora-desligada', state: '&copies=off', prepare: shown('Salvar também em outro local') },
    { name: 'fora-falha', state: '&copies=failed', prepare: shown('O último backup não foi enviado') },
    { name: 'fora-servidor', state: '&copies=off&places=several', prepare: shown('Salvar também', turnOn) },
    { name: 'fora-s3', state: '', prepare: shown('Último backup', chooseBucket) },
    { name: 'fora-chave', state: '', prepare: shown('Último backup', newKey) },
    { name: 'fora-ver-chave', state: '', prepare: shown('Último backup', showKey) },
    { name: 'fora-guarda', state: '&copies=kept', prepare: shown('Guarda o backup de') },
    { name: 'fora-confirmar', state: '&copies=replaced&places=several', prepare: shown('Vai para', confirmServer, 'Confirmar este servidor') },
  ]
  const spending = async (page: Page) => {
    await page.getByRole('switch', { name: /^GitHub/ }).check()
    await press(page, 'Gastam créditos')
    await page.getByText('não deixa apagar').scrollIntoViewIfNeeded()
  }
  const everyone = async (page: Page) => {
    await composer(page).pressSequentially('@')
    await expect(page.getByRole('option', { name: /@todos/ })).toBeVisible()
  }
  return [
    ...views.flatMap(({ name, state, prepare }): Screen[] => [
      { name: `config-${name}`, path: at(state), prepare, setup: atCareHour },
      { name: `celular-config-${name}`, path: at(state), size: phone, prepare, setup: atCareHour },
    ]),
    ...[
      { name: 'restaurar', path: '/?scene=nobody&places=linked&copies=there#/', prepare: opening('Restaurar um backup') },
      { name: 'restaurar-sem-entrada', path: '/?scene=nobody&places=linked&copies=closed#/', prepare: opening('Restaurar um backup') },
      { name: 'config-backup-sem-entrada', path: '/?scene=still&places=unsure&copies=kept#/configuracoes/fora', prepare: (page: Page) => expect(page.getByRole('button', { name: 'Ativar entrada por e-mail' })).toBeVisible() },
      { name: 'restaurar-recusada', path: '/?scene=nobody&places=linked&copies=refused#/', prepare: (page: Page) => expect(page.getByText('O envio não foi aceito.')).toBeVisible() },
      { name: 'restaurar-pedido', path: '/?scene=still&places=linked&copies=asked#/', prepare: (page: Page) => expect(page.getByRole('dialog', { name: 'Pedido de backup' })).toBeVisible() },
    ].flatMap((screen): Screen[] => [
      { ...screen, setup: atCareHour },
      { ...screen, name: `celular-${screen.name}`, size: phone, setup: atCareHour },
    ]),
    { name: 'celular-config-reserva', path: '/?scene=still#/configuracoes/limite', size: phone, prepare: opening('Mudar a reserva'), setup: limitsDay },
    { name: 'gastam-creditos', path: '/?scene=still#/agentes/ivo', prepare: spending },
    { name: 'celular-gastam-creditos', path: '/?scene=still#/agentes/ivo', size: phone, prepare: spending },
    { name: 'chamar-todos', path: '/?scene=still#/conversas', prepare: everyone },
    { name: 'celular-chamar-todos', path: '/?scene=still#/conversa/pix', size: phone, prepare: everyone },
  ]
}

/** The screens of the passwords, on a computer and on a phone. */
function siteScreens(): Screen[] {
  const settings = '/?scene=sites#/configuracoes'
  const signing = async (page: Page) => {
    await page.getByRole('textbox', { name: 'Nome de usuário ou e-mail' }).fill('marina')
    await page.getByLabel('Senha', { exact: true }).fill('segredo-de-luz')
  }
  const listed = (page: Page) => expect(page.getByRole('region', { name: 'Senhas dos sites' })).toContainText('mercadoexemplo.com')
  const keeping = async (page: Page) => {
    await listed(page)
    await press(page, 'Guardar uma senha')
    await page.getByRole('textbox', { name: 'Site' }).fill('luz.exemplo.com')
    await signing(page)
    await page.getByRole('switch', { name: 'Tobias' }).check()
    // The mailbox is known: the line of the e-mail is as it stays.
    await expect(page.getByRole('switch', { name: /^Pegar o código no e-mail/ })).toBeEnabled()
  }
  const states: Screen[] = [
    { name: 'senhas', path: `${settings}/senhas`, prepare: listed },
    { name: 'senhas-dados', path: `${settings}/dados`, prepare: (page) => expect(page.getByText('Rua das Acácias, 120')).toBeVisible() },
    { name: 'senhas-guardar', path: `${settings}/senhas`, prepare: keeping },
    {
      name: 'senhas-codigo',
      path: `${settings}/senhas`,
      prepare: async (page) => {
        await keeping(page)
        await page.getByLabel('Chave do aplicativo de códigos').fill('GEZDGNBVGY3TQOJQ')
        await page.getByRole('switch', { name: /^Pegar o código no e-mail/ }).check()
      },
    },
    {
      name: 'senhas-trazer',
      path: `${settings}/senhas`,
      prepare: async (page) => {
        await listed(page)
        await page.locator('input[type=file][accept*=".csv"]').setInputFiles(PASSWORDS)
        await expect(page.getByRole('button', { name: 'Trazer 3' })).toBeVisible()
      },
    },
    {
      name: 'senhas-cartao',
      path: `${settings}/dados`,
      prepare: async (page) => {
        await page.getByRole('button', { name: /^Cartão final 4021/ }).click()
        await expect(page.getByRole('dialog', { name: 'Cartão' }).getByLabel('Teto por dia')).toBeVisible()
      },
    },
    {
      name: 'senhas-palavras',
      path: `${settings}/dados`,
      prepare: async (page) => {
        await page.getByRole('button', { name: /^Palavras escondidas/ }).click()
        const form = page.getByRole('dialog', { name: 'Palavras escondidas' })
        for (const word of ['abacaxi', 'goiaba']) {
          await form.getByLabel(/^Palavra para esconder/).fill(word)
          await form.getByRole('button', { name: 'Esconder' }).click()
          await expect(form.getByLabel(/^Palavra para esconder/)).toHaveValue('')
        }
        await expect(form.getByRole('listitem')).toHaveCount(2)
      },
    },
    {
      name: 'senhas-logins',
      path: `${settings}/senhas`,
      prepare: async (page) => {
        const logins = page.getByRole('region', { name: 'Sites com login' })
        await expect(logins).toContainText('mercado.exemplo.com')
        await logins.scrollIntoViewIfNeeded()
      },
    },
    {
      name: 'senhas-antes-de-mandar',
      path: '/?scene=sites#/conversa/petshop',
      prepare: async (page) => {
        await write('a senha do mercado é Girassol#2026')(page)
        await page.getByRole('button', { name: 'Enviar', exact: true }).click()
        await expect(page.getByRole('alertdialog', { name: 'Isto parece uma senha' })).toBeVisible()
        await expect(page.getByRole('textbox', { name: 'Peça, anote ou pergunte' })).toHaveValue('a senha do mercado é ••••••••')
      },
    },
    { name: 'senhas-entrar', path: '/?scene=sites#/conversa/luz', prepare: signing },
    { name: 'senhas-pagar', path: '/?scene=sites#/conversa/petshop', prepare: (page) => expect(page.getByText('Cartão final 4021')).toBeVisible() },
    { name: 'senhas-inicio', path: '/?scene=sites', prepare: (page) => expect(page.getByLabel('Código de trás do cartão')).toBeVisible() },
  ]
  return states.flatMap((one) => [one, { ...one, name: `${one.name}-phone`, size: phone }])
}

/** Each state of talking and listening, on a computer and on a phone. */
function voiceScreens(): Screen[] {
  const off = '/?scene=still&voice=off#/conversa/agenda'
  const states: Screen[] = [
    { name: 'voice-composer', path: VOICE, prepare: (page) => expect(page.getByRole('button', { name: 'Falar' })).toBeVisible() },
    { name: 'voice-recording', path: VOICE, prepare: async (page) => holdMic(page).then(() => recorded(page)) },
    { name: 'voice-dictating', path: VOICE, prepare: async (page) => press(page, 'Falar').then(() => recorded(page)) },
    { name: 'voice-spoken', path: VOICE, prepare: answeredAloud },
    { name: 'voice-listening', path: VOICE, prepare: async (page) => answeredAloud(page).then(() => press(page, 'Ouvir')) },
    { name: 'voice-denied', path: VOICE, setup: (page) => page.addInitScript(TALK.deny), prepare: (page) => press(page, 'Falar') },
    { name: 'voice-off', path: off, prepare: opening('Falar') },
    {
      name: 'voice-getting',
      path: off,
      prepare: async (page) => {
        await opening('Falar')(page)
        await press(page, 'Baixar e ativar')
        await expect(page.getByRole('progressbar')).toBeVisible()
      },
    },
    { name: 'voice-unable', path: '/?scene=still&voice=unable#/conversa/agenda', prepare: opening('Falar') },
    { name: 'voice-settings', path: '/?scene=still&voice=off#/configuracoes/aparencia', prepare: settingsLoaded },
    {
      name: 'voice-own',
      path: '/?scene=still&voice=on#/configuracoes/aparencia',
      prepare: async (page) => {
        await press(page, 'Gerenciar')
        await page.getByRole('radiogroup', { name: 'Velocidade da fala' }).scrollIntoViewIfNeeded()
      },
    },
    { name: 'voice-heard-first', path: VOICE, prepare: async (page) => press(page, 'Falar').then(() => recorded(page)).then(() => press(page, 'Ouvir antes')) },
    {
      name: 'voice-cleaned',
      path: `/?scene=still&voice=on&heard=${encodeURIComponent('É... quero quero um vaso.')}#/conversa/agenda`,
      prepare: async (page) => press(page, 'Falar').then(() => recorded(page)).then(() => press(page, 'Colocar no campo')),
    },
    { name: 'share', path: '/?scene=still', prepare: shareBill },
  ]
  return states.flatMap((one) => [one, { ...one, name: `${one.name}-phone`, size: phone }])
}

/** A meeting being noted, at the time and loudness of its drawing. */
function notingScreens(): Screen[] {
  const noting: Screen = {
    name: 'noting',
    path: VOICE,
    setup: async (page) => {
      await page.clock.install()
      await page.addInitScript(TALK.hum, SPEAKING_VOLUME)
      await page.addInitScript(TALK.noScreen)
    },
    prepare: async (page) => {
      await takeNotes(page)
      await listening(page)
      await expect(filled(page)).toBeVisible()
      await page.clock.fastForward('24:10')
      await expect(notingCard(page)).toContainText('24:1')
    },
  }
  return [noting, { ...noting, name: 'tablet-noting', size: tablet }, { ...noting, name: 'celular-noting', size: phone }]
}

/** Each state of a call, on a computer and on a phone, and what is left of one in its conversation. */
function callScreens(): Screen[] {
  const call = (scene: string) => `/?scene=still&voice=on&call=${scene}#/conversa/presente`
  const answered = async (page: Page) => {
    await press(page, 'Ligar')
    await expect(page.getByRole('button', { name: 'Desligar' })).toBeVisible()
  }
  const option = (name: string, then: string | RegExp) => async (page: Page) => {
    await answered(page)
    await press(page, 'Opções da ligação')
    await press(page, name)
    await expect(page.getByText(then)).toBeVisible()
  }
  const states: Screen[] = [
    ...(['listening', 'thinking', 'speaking', 'onHold', 'asking'] as const).map((state) => ({ name: `call-${state}`, path: call(state), prepare: answered })),
    {
      name: 'call-muted',
      path: call('listening'),
      setup: (page) => page.addInitScript(TALK.hum),
      prepare: async (page) => {
        await answered(page)
        await press(page, 'Microfone')
        await expect(page.locator('footer').getByText('Seu microfone está desativado')).toBeVisible()
      },
    },
    {
      name: 'call-minimized',
      path: call('listening'),
      prepare: async (page) => {
        await answered(page)
        await page.getByRole('link', { name: 'Voltar à conversa sem desligar' }).click()
        await expect(page.getByRole('link', { name: 'Voltar à ligação' })).toBeVisible()
      },
    },
    { name: 'call-kept', path: call('listening'), prepare: (page) => expect(page.getByText('Ligação de 3 min')).toBeVisible() },
    { name: 'call-ringing', path: call('ringing'), prepare: (page) => expect(page.getByRole('button', { name: 'Atender' })).toBeVisible() },
    { name: 'call-elsewhere', path: call('elsewhere'), prepare: (page) => expect(page.getByRole('button', { name: 'Trazer para cá' })).toBeVisible() },
    {
      name: 'call-showing',
      path: call('listening'),
      setup: (page) => page.addInitScript(TALK.screen),
      prepare: async (page) => {
        await answered(page)
        await press(page, 'Mostrar a tela')
        await expect(page.getByText('Você está mostrando a tela')).toBeVisible()
        // With motion reduced a colour takes a few frames to reach what is inside the lit button.
        await expect(page.getByRole('button', { name: 'Mostrar a tela' }).locator('svg')).toHaveCSS('color', 'rgb(16, 18, 20)')
      },
    },
    { name: 'call-part', path: '/?scene=still&voice=old&call=listening#/conversa/presente', prepare: opening('Ligar') },
    { name: 'call-recording', path: call('listening'), prepare: option('Gravar a ligação', /^Gravando,/) },
    { name: 'call-hold', path: call('listening'), prepare: option('Segurar para falar', 'Segure para falar') },
    {
      name: 'call-site',
      path: call('site'),
      prepare: async (page) => {
        await answered(page)
        await expect(page.getByRole('region', { name: 'Tela de Dora' })).toBeVisible()
      },
    },
    { name: 'call-recorded', path: call('recorded'), prepare: (page) => expect(page.getByRole('region', { name: 'Ligação com Dora' })).toBeVisible() },
  ]
  const onPhones: Screen[] = states.map((one) => ({ ...one, name: `${one.name}-phone`, size: phone }))
  // A phone is held in the hand, where the camera takes the place of the screen.
  const camera: Screen = {
    name: 'call-camera-phone',
    path: call('listening'),
    size: phone,
    setup: async (page) => {
      const session = await page.context().newCDPSession(page)
      await session.send('Emulation.setTouchEmulationEnabled', { enabled: true })
    },
    prepare: async (page) => {
      await answered(page)
      await press(page, 'Câmera')
      await expect(page.getByText('Você está mostrando a câmera')).toBeVisible()
    },
  }
  const voice: Screen = {
    name: 'bot-voz',
    path: '/?scene=still&voice=on#/agentes/dora',
    prepare: (page) => page.getByRole('combobox', { name: 'Voz' }).scrollIntoViewIfNeeded(),
  }
  return [
    ...states,
    ...onPhones.filter((one) => one.name !== 'call-showing-phone'),
    camera,
    { name: 'tablet-call-speaking', path: call('speaking'), size: tablet, prepare: answered },
    voice,
    { ...voice, name: 'celular-bot-voz', size: phone },
  ]
}

const menuOfTobias = (page: Page): Promise<void> => openMore(page, botList(page), 'Tobias')

/** A bot and a group kept on top. */
async function pinning(page: Page): Promise<void> {
  await openMore(page, botList(page), 'Tobias')
  await itemOf(page, 'Fixar no topo').click()
  await openMore(page, groupList(page), 'Casa')
  await itemOf(page, 'Fixar no topo').click()
  await page.mouse.move(0, 0)
}

/** A bot in the hand, over the place it would land. */
async function dragging(page: Page): Promise<void> {
  await expect(moreOf(page, 'Dora')).toBeAttached()
  const from = (await lineOf(botList(page), 'Dora').boundingBox())!
  const to = (await lineOf(botList(page), 'Ivo').boundingBox())!
  await page.mouse.move(from.x + 40, from.y + 30)
  await page.mouse.down()
  await page.mouse.move(to.x + 70, to.y + 16, { steps: 8 })
  // A browser says where the pointer is over and over; here only a move does.
  await page.mouse.move(to.x + 70, to.y + 12)
  await expect(page.locator('[data-in-hand]')).toBeVisible()
}

const SIZES = [
  { prefix: '', size: undefined },
  { prefix: 'tablet-', size: tablet },
  { prefix: 'celular-', size: phone },
]

/** The bots by subject, what is left to read and the muting, to be compared with their drawings. */
function contactScreens(): Screen[] {
  const setup = async (page: Page) => {
    await atDrawingHour(page)
    // On a tablet the menu may start folded: these are of one where it was opened.
    await unfolded(page)
    // Seen after what it last finished, so that no bot says it is done, and one folder is shut.
    await page.addInitScript(() => {
      localStorage.setItem('anarchy.seen', JSON.stringify({ since: Date.parse('2026-12-22T09:00:00-03:00'), agents: [] }))
      localStorage.setItem('bot-folder:trabalho', 'shut')
    })
  }
  const muting = async (page: Page) => {
    await openMore(page, contacts(page).getByRole('list', { name: 'Casa' }), 'Dora')
    await itemOf(page, 'Silenciar').click()
    await appears('dialog', 'Silenciar Dora')(page)
  }
  const calling = async (page: Page) => {
    await press(page, 'Buscar')
    await page.getByRole('radio', { name: 'Não lidas, 2' }).check()
    await page.getByRole('combobox', { name: 'Buscar nas conversas' }).fill('@do')
    await expect(page.getByRole('option')).toHaveCount(2)
    // Only the chosen line shows what Enter does; the other's arrow is let go before the picture.
    await expect(page.getByRole('option').last().locator('.icon')).toBeHidden()
  }
  const mutingRoutines = async (page: Page) => {
    await muting(page)
    await page.getByRole('radio', { name: 'Só as rotinas' }).check()
  }
  const shelved = (page: Page) => expect(contacts(page).getByRole('list', { name: 'Casa' })).toBeVisible()
  return SIZES.flatMap(({ prefix, size }) =>
    Object.entries({ 'bots-por-assunto': shelved, calar: muting, 'calar-rotinas': mutingRoutines, 'o-que-falta-ler': calling }).map(([name, prepare]): Screen => ({
      name: `${prefix}${name}`,
      path: '/?scene=contacts#/conversas',
      size,
      setup,
      prepare,
    })),
  )
}

/** A new server, its two questions and what they can say, then with larger letters and at twice the zoom. */
function preparingScreens(): Screen[] {
  const first = '/?scene=first'
  const account = appears('heading', ACCOUNT)
  const bot = async (page: Page) => pastAccount(page)
  const connected = async (page: Page) => connectAccount(page)
  const atBot = (button: string, dialog: string) => async (page: Page) => {
    await pastAccount(page)
    await press(page, button)
    await appears('dialog', dialog)(page)
  }
  const card = async (page: Page) => {
    const settings = page.getByRole('region', { name: 'Este servidor' })
    await settings.evaluate((element) => element.scrollIntoView({ block: 'center' }))
  }
  const renaming = async (page: Page) => {
    await card(page)
    await press(page, 'Renomear')
    await appears('dialog', 'Mudar nome do servidor')(page)
  }
  const larger = (page: Page) => page.addInitScript(() => localStorage.setItem('letters', 'larger'))
  const zoomed = { width: 720, height: 450 }
  const narrowest = { width: 320, height: 640 }
  const settings = '/?scene=still&called=Casa#/configuracoes/servidor'
  return [
    ...SIZES.flatMap(({ prefix, size }): Screen[] => [
      { name: `${prefix}instalar1`, path: first, size, prepare: account },
      { name: `${prefix}instalar1-conectado`, path: first, size, prepare: connected },
      { name: `${prefix}instalar1-com-nome`, path: `${first}&called=Casa`, size, prepare: connected },
      { name: `${prefix}instalar1-sem-internet`, path: `${first}&has=account&computer=offline`, size, prepare: account },
      { name: `${prefix}instalar1-sem-programa`, path: `${first}&has=notool`, size, prepare: account },
      { name: `${prefix}instalar2`, path: first, size, prepare: bot },
      { name: `${prefix}servidor-nome`, path: settings, size, prepare: card },
      { name: `${prefix}servidor-nome-janela`, path: settings, size, prepare: renaming },
    ]),
    { name: 'estreito-instalar1', path: first, size: narrowest, prepare: account },
    ...[
      { number: 1, prepare: account },
      { number: 2, prepare: bot },
    ].flatMap(({ number, prepare }): Screen[] => [
      { name: `letras-larger-instalar${number}`, path: first, setup: larger, prepare },
      { name: `letras-larger-celular-instalar${number}`, path: first, setup: larger, size: phone, prepare },
      { name: `zoom-instalar${number}`, path: first, size: zoomed, prepare },
    ]),
    { name: 'instalar-modelos', path: first, prepare: atBot('Ver modelos', 'Ver modelos') },
    { name: 'celular-instalar-rosto', path: first, size: phone, prepare: atBot('Escolher o rosto', 'Rosto') },
  ]
}

/** The card of the program in each state of its drawing, and its two windows. */
function programScreens(): Screen[] {
  const at = (state: string) => `/?scene=still${state && `&program=${state}`}#/configuracoes/servidor`
  const card = (page: Page) => page.getByRole('region', { name: 'O programa' })
  const shown = async (page: Page) => {
    await expect(card(page)).toContainText(/Versão( atual:)? 1\.4/)
    await card(page).evaluate((element) => element.scrollIntoView({ block: 'center' }))
  }
  const opened = (button: string, dialog: string) => async (page: Page) => {
    await shown(page)
    await (await programOptions(page)).getByRole('button', { name: button }).click()
    await appears('dialog', dialog)(page)
  }
  const updates = opened('Mudar horário e tipo de versão', 'Atualizações')
  const changes = opened('O que mudou', 'O que mudou na 1.5')
  const larger = (page: Page) => page.addInitScript(() => localStorage.setItem('letters', 'larger'))
  const each = SIZES.flatMap(({ prefix, size }) => [
    ...['', 'new', 'back', 'apart', 'stopped'].map((state): Screen => ({ name: `${prefix}versoes-${state || 'em-dia'}`, path: at(state), size, prepare: shown })),
    { name: `${prefix}versoes-janela`, path: at(''), size, prepare: updates },
    ...([['celular', 'Entrar no celular'], ['parar', 'Parar tudo?'], ['janela', 'Você pode fechar a janela']] as const).map(
      ([asked, title]): Screen => ({ name: `${prefix}relogio-${asked}`, path: `/?scene=still#/${asked}`, size, prepare: appears('dialog', title) }),
    ),
    { name: `${prefix}versoes-mudou`, path: at('new'), size, prepare: changes },
  ])
  return [
    ...each,
    { name: 'letras-larger-celular-versoes-janela', path: at(''), size: phone, setup: larger, prepare: updates },
    { name: 'letras-larger-celular-versoes-mudou', path: at('new'), size: phone, setup: larger, prepare: changes },
    { name: 'letras-larger-celular-versoes-voltou', path: at('apart'), size: phone, setup: larger, prepare: shown },
    // At twice the zoom.
    { name: 'zoom-versoes-janela', path: at(''), size: { width: 720, height: 450 }, prepare: updates },
    { name: 'zoom-versoes-mudou', path: at('new'), size: { width: 720, height: 450 }, prepare: changes },
  ]
}

/** The row that keeps the computer awake, in each state of its drawing, and its window. */
function awakeScreens(): Screen[] {
  const row = async (page: Page) => {
    await programOptions(page)
    const kept = page.getByRole('switch', { name: 'Impedir a suspensão do computador' })
    await kept.evaluate((element) => element.scrollIntoView({ block: 'center' }))
    return kept
  }
  const shown = async (page: Page) => void (await row(page))
  const asked = async (page: Page) => {
    await (await row(page)).click()
    await appears('dialog', 'Impedir a suspensão do computador?')(page)
  }
  return SIZES.flatMap(({ prefix, size }) => [
    ...['off', 'held', 'battery', 'refused'].map((state): Screen => ({ name: `${prefix}acordado-${state}`, path: `/?scene=still&awake=${state}#/configuracoes/servidor`, size, prepare: shown })),
    { name: `${prefix}acordado-janela`, path: '/?scene=still#/configuracoes/servidor', size, prepare: asked },
  ])
}

/** Where the server telling that it exists is seen: the settings and what goes. */
function mapScreens(): Screen[] {
  const rows = async (page: Page) => {
    await programOptions(page)
    const row = page.getByRole('switch', { name: 'Aparecer no mapa de uso' })
    await row.evaluate((element) => element.scrollIntoView({ block: 'center' }))
  }
  const whatGoes = async (page: Page) => {
    await rows(page)
    await page.getByRole('button', { name: /^Ver o que é enviado/ }).click()
    await appears('dialog', 'O que este servidor informa')(page)
  }
  const settings = '/?scene=still#/configuracoes/servidor'
  return [
    { name: 'mapa-config', path: settings, prepare: rows },
    { name: 'mapa-config-celular', path: settings, size: phone, prepare: rows },
    { name: 'mapa-janela', path: settings, prepare: whatGoes },
    { name: 'mapa-janela-celular', path: settings, size: phone, prepare: whatGoes },
  ]
}

/** Every screen that needs a bot, on a server that has none yet. */
function botlessScreens(): Screen[] {
  const said = (page: Page) => expect(page.getByText(/Nenhum bot ainda/).first()).toBeVisible()
  const parts = { inicio: '', conversas: '#/conversas', rotinas: '#/rotinas', automacoes: '#/automacoes', fluxos: '#/fluxos', quadro: '#/quadro', paginas: '#/paginas' }
  return [
    ...SIZES.flatMap(({ prefix, size }) =>
      Object.entries(parts).map(([name, address]): Screen => ({ name: `${prefix}sem-bot-${name}`, path: `/?scene=nobody${address}`, size, prepare: said })),
    ),
    {
      name: 'sem-bot-busca',
      path: '/?scene=nobody#/conversas',
      prepare: async (page) => {
        await press(page, 'Buscar')
        await expect(page.getByRole('dialog')).toContainText('Nenhum bot ainda')
      },
    },
  ]
}

/** A routine that learned to run without its bot, in each moment of its drawing. */
const learnedScreens = (): Screen[] => {
  const shown = (name: string) => (page: Page) => page.getByRole('region', { name }).scrollIntoViewIfNeeded()
  const setup = (page: Page) => page.clock.setFixedTime(new Date('2026-12-24T13:30:00-03:00'))
  return [
    { name: 'aprendida-lista', path: '/?scene=learned#/rotinas', prepare: appears('link', /Preço da passagem.*Sem custo/) },
    { name: 'aprendida-rotina', path: '/?scene=learned#/rotinas/passagem', prepare: shown('Executa sem custo') },
    { name: 'aprendendo-rotina', path: '/?scene=learned#/rotinas/hotel', prepare: shown('Aprendendo a fazer sem custo') },
    { name: 'aprendida-mudou', path: '/?scene=learned#/rotinas/feira', prepare: shown('O site mudou') },
    { name: 'aprendida-aviso', path: '/?scene=learned#/conversa/passagem', prepare: shown('Executa sem custo') },
  ].flatMap((screen): Screen[] => [
    { ...screen, setup },
    { ...screen, name: `celular-${screen.name}`, size: phone, setup },
  ])
}

/** The first days, the month told at its end, the search of the settings, the help and a problem told. */
function firstDaysScreens(): Screen[] {
  const monthEnd = (page: Page) => page.clock.setFixedTime(new Date('2026-12-31T12:00:00-03:00'))
  const asked = async (page: Page) => {
    await page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('gastar')
  }
  const help = async (page: Page) => {
    await page.getByRole('button', { name: /^Ajuda/ }).click()
    await expect(page.getByRole('dialog')).toBeVisible()
  }
  const answers = async (page: Page) => {
    await help(page)
    await page.getByRole('button', { name: /^Como fazer/ }).click()
    await page.getByRole('dialog').getByText('Como crio um bot?').click()
  }
  const problem = async (page: Page) => {
    await help(page)
    await page.getByRole('button', { name: /^Relatar um problema/ }).click()
  }
  const settings = '/?scene=still#/configuracoes'
  // What waits for the person comes first in the column: the card is brought whole into the picture.
  const card = (name: string) => async (page: Page) => {
    await page.getByRole('region', { name }).evaluate((section) => section.scrollIntoView({ block: 'end' }))
  }
  // The demo comes with the bot already tied: the drawing is there once it is connected again.
  const drawing = async (page: Page) => {
    await telegram(page)
    const form = page.getByRole('dialog', { name: 'Telegram' })
    await form.getByRole('button', { name: 'Desconectar' }).click()
    await page.getByRole('dialog', { name: 'Desconectar o Telegram?' }).getByRole('button', { name: 'Desconectar' }).click()
    await form.getByLabel('Token do bot').fill('123456:test-token')
    await page.keyboard.press('Enter')
    await expect(form.getByRole('link', { name: 'Abrir no Telegram' })).toBeVisible()
  }
  return [
    { name: 'primeiros-passos', path: '/?scene=days&voice=on', setup: atDrawingHour, prepare: card('Primeiros passos') },
    { name: 'seu-mes', path: '/?scene=days', setup: monthEnd, prepare: card('Seu dezembro') },
    { name: 'telegram-desenho', path: '/?scene=still#/configuracoes/avisos', prepare: drawing },
    // The same first days, read in Spanish.
    {
      name: 'espanhol-primeiros-passos',
      path: '/?scene=days&voice=on',
      setup: async (page: Page) => {
        await atDrawingHour(page)
        await page.addInitScript(() => localStorage.setItem('language', 'es'))
      },
      prepare: card('Primeros pasos'),
    },
    { name: 'config-busca', path: settings, prepare: asked },
    { name: 'ajuda', path: settings, prepare: help },
    { name: 'ajuda-respostas', path: settings, prepare: answers },
    { name: 'contar-problema', path: settings, prepare: problem },
  ].flatMap((screen) => [screen, { ...screen, name: `celular-${screen.name}`, size: phone }])
}

const screens: Screen[] = [
  // The messages ready to who waited, being rewritten, and the list of who waits.
  ...everySize.flatMap(({ name, size }): Screen[] => [
    { name: `${name}quem-espera`, path: '/?scene=told#/conversa/botas', size, prepare: (page) => expect(page.getByText('Para Marina')).toBeVisible() },
    {
      name: `${name}quem-espera-mudando`,
      path: '/?scene=told#/conversa/botas',
      size,
      prepare: async (page) => {
        await page.getByRole('button', { name: 'Mudar', exact: true }).click()
        await expect(page.getByRole('textbox', { name: 'Marina' })).toBeVisible()
      },
    },
    { name: `${name}quem-espera-lista`, path: '/?scene=told#/memoria/notas/nina', size, prepare: showing('Quem está esperando') },
  ]),
  ...learnedScreens(),
  ...firstDaysScreens(),
  // What is offered, with the numbers of a week, and how often the bot comes.
  ...[
    { name: 'oferecer-inicio', path: '/?scene=offers', prepare: showing('Uma boa semana é') },
    { name: 'oferecer-config', path: '/?scene=offers#/configuracoes/sugestoes', prepare: showing('Temas') },
  ].flatMap(atEverySize),
  // The day of the drawings, to be compared with them.
  ...[
    { name: 'dia-inicio', path: '/?scene=day' },
    {
      name: 'dia-conversa',
      path: '/?scene=day#/conversa/viagem',
      // The button of the flow arrives after the strip does.
      prepare: (page: Page) => expect(page.getByRole('button', { name: 'Parar o fluxo' })).toBeVisible(),
    },
    { name: 'dia-bot', path: '/?scene=day#/agentes/ivo' },
    { name: 'arrumar-menu', path: '/?scene=day#/conversas', prepare: menuOfTobias },
    { name: 'arrumar-fixados', path: '/?scene=day#/conversas', prepare: pinning },
    { name: 'arrumar-arrastando', path: '/?scene=day#/conversas', prepare: dragging },
    { name: 'dia-apps', path: '/?scene=day#/apps' },
    { name: 'dia-rotinas', path: '/?scene=hours#/rotinas' },
    { name: 'dia-fluxos', path: '/?scene=paths#/fluxos/viagem', prepare: choosingLastStep },
    { name: 'dia-pedidos', path: '/?scene=asks#/conversa/escola', prepare: joinedRequests },
    {
      name: 'quadro',
      path: '/?scene=board#/quadro',
      prepare: (page: Page) => expect(page.getByRole('heading', { name: 'Responder a escola' })).toBeVisible(),
    },
    {
      name: 'automacoes',
      path: '/?scene=board#/automacoes',
      prepare: (page: Page) => expect(page.getByRole('link', { name: /Chega e-mail da escola/ })).toBeVisible(),
    },
    { name: 'agenda', path: '/?scene=life#/agenda', prepare: agendaLoaded },
    { name: 'correio', path: '/?scene=life#/email', prepare: mailLoaded },
    { name: 'ligar-agenda', path: '/?scene=day#/agenda', prepare: appears('heading', 'Conectar a agenda') },
    { name: 'ligar-correio', path: '/?scene=day#/email', prepare: appears('heading', 'Conectar o e-mail') },
    { name: 'entrar-correio', path: '/?scene=day&entry#/email', prepare: entering('Entrar com Microsoft') },
    { name: 'entrar-agenda', path: '/?scene=day&entry#/agenda', prepare: entering('Entrar com Google') },
    { name: 'entrar-fora-do-ar', path: '/?scene=day&entry=down#/email', prepare: entering('Entrar com Google') },
    { name: 'entrar-esperando', path: '/?scene=day&entry#/email', prepare: waitingToEnter },
    { name: 'entrar-loja', path: '/?scene=store&entry#/prontos/servicos', prepare: theWholeOfGoogle },
  ].flatMap((screen): Screen[] => [
    { ...screen, setup: atDrawingHour },
    { ...screen, name: `celular-${screen.name}`, size: phone, setup: atDrawingHour },
  ]),
  ...trustScreens(),
  ...requestScreens(),
  ...['dinheiro', 'listas', 'saude'].flatMap((app): Screen[] => [
    { name: app, path: `/?scene=things#/${app}`, setup: atDrawingHour, prepare: appLoaded(app) },
    { name: `tablet-${app}`, path: `/?scene=things#/${app}`, size: tablet, setup: atDrawingHour, prepare: appLoaded(app) },
    { name: `celular-${app}`, path: `/?scene=things#/${app}`, size: phone, setup: atDrawingHour, prepare: appLoaded(app) },
    { name: `vazio-${app}`, path: `/?scene=day#/${app}`, setup: atDrawingHour },
  ]),
  { name: 'celular-compras', path: '/?scene=things#/listas/Compras', size: phone, setup: atDrawingHour, prepare: (page) => expect(page.getByText('Tomate')).toBeVisible() },
  { name: 'contatos', path: '/?scene=things#/listas/@contact', setup: atDrawingHour, prepare: appears('heading', 'Contatos') },
  { name: 'carro-e-casa', path: '/?scene=things#/listas/@upkeep', setup: atDrawingHour, prepare: appears('heading', 'Carro e casa') },
  { name: 'encomendas', path: '/?scene=things#/listas/@parcel', setup: atDrawingHour, prepare: appears('heading', 'Encomendas') },
  { name: 'habitos', path: '/?scene=things#/listas/@habit', setup: atDrawingHour, prepare: appears('heading', 'Hábitos') },
  { name: 'gasto-novo', path: '/?scene=things#/dinheiro', setup: atDrawingHour, prepare: opening('Anotar um gasto') },
  { name: 'remedio-novo', path: '/?scene=things#/saude', setup: atDrawingHour, prepare: opening('Anotar') },
  ...[
    { name: 'arquivos', size: undefined },
    { name: 'tablet-arquivos', size: tablet },
    { name: 'celular-arquivos', size: phone },
  ].flatMap(({ name, size }): Screen[] => [
    { name, size, path: '/?scene=things#/arquivos', setup: atDrawingHour, prepare: inTheFolderOfTheTrip },
    {
      name: `${name}-planilha`,
      size,
      path: '/?scene=things#/arquivos/pousadas',
      setup: atDrawingHour,
      prepare: async (page) => {
        // On a phone the open file is alone on the screen.
        if (size !== phone) await inTheFolderOfTheTrip(page)
        await page.getByRole('gridcell', { name: '640' }).click()
      },
    },
  ]),
  // What the files have beside the list, at the width of a computer and of a phone.
  ...[
    {
      name: 'arquivos-recentes',
      path: '/?scene=things#/arquivos',
      setup: atDrawingHour,
      prepare: (page: Page) => page.getByRole('radio', { name: 'Recentes' }).check(),
    },
    {
      name: 'arquivos-quem-ve',
      path: '/?scene=things#/arquivos',
      setup: atDrawingHour,
      prepare: async (page: Page) => {
        // Exact: a file is called "Viagem para Recife".
        await page.getByRole('button', { name: 'Opções de Viagem', exact: true }).click()
        await press(page, 'Quem vê e quem edita')
        await expect(page.getByRole('dialog')).toContainText('Dono')
      },
    },
    {
      name: 'arquivos-link',
      path: '/?scene=things#/arquivos',
      setup: atDrawingHour,
      prepare: async (page: Page) => {
        await press(page, 'Opções de Passagens')
        await press(page, 'Enviar por link')
        await expect(page.getByRole('dialog')).toContainText('Aberto 2 vezes')
      },
    },
    {
      name: 'arquivos-foto',
      path: '/?scene=things#/arquivos/convite',
      setup: async (page: Page) => {
        await servePictures(page)
        await atDrawingHour(page)
      },
      prepare: opening('Ver Convite do jantar em tela cheia'),
    },
    {
      name: 'arquivos-link-aberto',
      path: '/p/demo',
      setup: (page: Page) => publicCopy(page, undefined, filesCopy),
      prepare: appears('heading', 'Viagem'),
    },
  ].flatMap((screen): Screen[] => [screen, { ...screen, name: `celular-${screen.name}`, size: phone }]),
  // A document that waits for a yes, read on the whole screen, slides and a board.
  ...[
    { name: 'documento-aprovar', file: 'regras', prepare: appears('button', 'Aprovar') },
    {
      name: 'documento-aprovado',
      file: 'regras',
      prepare: async (page: Page) => {
        await press(page, 'Aprovar')
        await expect(page.getByText('Versão 3, aprovada')).toBeVisible()
      },
    },
    {
      name: 'documento-leitura',
      file: 'regras',
      prepare: async (page: Page) => {
        // The card of the approval has its own "Ler": the one of the header comes first.
        await page.getByRole('button', { name: 'Ler', exact: true }).first().click()
        await expect(page.getByRole('dialog')).toContainText('1 min de leitura')
      },
    },
    { name: 'slides', file: 'recife', prepare: appears('button', 'Apresentar') },
    { name: 'slides-apresentando', file: 'recife', prepare: opening('Apresentar') },
    { name: 'quadro-branco', file: 'festa', prepare: appears('button', 'Nota: Quem leva o bolo?') },
    { name: 'quadro-branco-tarefas', file: 'festa', prepare: opening('Gerar tarefas') },
  ].flatMap(({ name, file, prepare }): Screen[] => {
    const screen = { name, path: `/?scene=documents#/arquivos/${file}`, setup: atDrawingHour, prepare }
    return [screen, { ...screen, name: `celular-${name}`, size: phone }]
  }),
  { name: 'nota', path: '/?scene=things#/listas', setup: atDrawingHour, prepare: noting },
  { name: 'celular-nota', path: '/?scene=things#/listas', size: phone, setup: atDrawingHour, prepare: noting },
  ...[
    { name: 'compras-com-voz', path: '/?scene=things&voice=on#/listas/Compras', prepare: (page: Page) => expect(page.getByText('Tomate', { exact: true })).toBeVisible() },
    { name: 'remedio-ate-quando', path: '/?scene=things#/saude', prepare: lastDay },
  ].flatMap(atEverySize),
  // A dialog and lines in a card: a tablet shows them as a computer does.
  ...[
    { name: 'nota-com-voz', path: '/?scene=things&voice=on#/listas', prepare: noting },
    { name: 'pedido-toda-vez', path: '/?scene=still&each' },
    { name: 'resposta-quanto-levou', path: '/?scene=still&took#/conversa/pix', prepare: timeShown },
  ].flatMap((screen): Screen[] => [
    { ...screen, setup: atDrawingHour },
    { ...screen, name: `celular-${screen.name}`, size: phone, setup: atDrawingHour },
  ]),
  { name: 'tablet-quadro', path: '/?scene=board#/quadro', size: tablet, setup: atDrawingHour },
  ...everySize.flatMap(({ name, size }): Screen[] => [
    { name: `${name}quadro-partes`, size, path: '/?scene=parts#/quadro/festa/partes', setup: atDrawingHour, prepare: appears('heading', 'Partes') },
    { name: `${name}rendimento`, size, path: '/?scene=parts#/rendimento', setup: atDrawingHour, prepare: appears('heading', 'Cada bot') },
    { name: `${name}equipe-rendimento`, size, path: '/?scene=teams#/equipe/faculdade/rendimento', setup: atDrawingHour, prepare: appears('heading', 'Cada bot') },
  ]),
  { name: 'celular-quadro-urgente', path: '/?scene=parts#/quadro', size: phone, setup: atDrawingHour, prepare: appears('heading', 'Responder a escola') },
  { name: 'tablet-automacoes', path: '/?scene=board#/automacoes', size: tablet, setup: atDrawingHour },
  { name: 'tablet-agenda', path: '/?scene=life#/agenda', size: tablet, setup: atDrawingHour, prepare: agendaLoaded },
  { name: 'tablet-correio', path: '/?scene=life#/email', size: tablet, setup: atDrawingHour, prepare: mailLoaded },
  { name: 'celular-carta', path: '/?scene=life#/email/escola', size: phone, setup: atDrawingHour, prepare: appears('heading', 'Confirmação do passeio') },
  { name: 'agenda-marcar', path: '/?scene=life#/agenda', setup: atDrawingHour, prepare: opening('Agendar') },
  { name: 'correio-escrever', path: '/?scene=life#/email', setup: atDrawingHour, prepare: opening('Escrever') },
  ...[
    { name: '', size: undefined },
    { name: 'celular-', size: phone },
  ].flatMap(({ name, size }): Screen[] => [
    { name: `${name}f458-pastas`, size, path: '/?scene=life#/email', setup: atDrawingHour, prepare: async (page) => press(page, 'Todas') },
    { name: `${name}f459-regra`, size, path: '/?scene=life#/email', setup: atDrawingHour, prepare: newRule },
    { name: `${name}f461-respostas`, size, path: '/?scene=life#/email/p.i.1.2', setup: atDrawingHour, prepare: async (page) => press(page, 'Respostas prontas') },
    { name: `${name}f464-mes`, size, path: '/?scene=life#/agenda', setup: atDrawingHour, prepare: async (page) => page.getByRole('radio', { name: 'Mês' }).check() },
    { name: `${name}f394-convite`, size, path: '/?scene=life#/agenda', setup: atDrawingHour, prepare: inviteToDentist },
    { name: `${name}f465-livre`, size, path: house, setup: atDrawingHour, prepare: async (page) => press(page, 'Ver horário') },
  ]),
  { name: 'celular-automacoes-frase', path: '/?scene=board#/automacoes/escola', size: phone, setup: atDrawingHour },
  { name: 'tablet-dia-rotinas', path: '/?scene=hours#/rotinas', size: tablet, setup: atDrawingHour },
  { name: 'tablet-dia-fluxos', path: '/?scene=paths#/fluxos/viagem', size: tablet, setup: atDrawingHour, prepare: choosingLastStep },
  { name: 'fluxo-proposto', path: '/?scene=still#/fluxos/semana', prepare: appears('textbox', 'Nome do fluxo') },
  { name: 'celular-fluxo-proposto', path: '/?scene=still#/fluxos/semana', size: phone, prepare: appears('textbox', 'Nome do fluxo') },
  { name: 'conversa', path: '/?scene=still#/conversas' },
  // The whole of it, as the drawing has it, and what a window shows of it.
  { name: 'ajustes', path: '/?scene=still#/conversa/ajustes', size: { width: 1440, height: 1700 }, prepare: adjustmentsLoaded },
  { name: 'celular-ajustes', path: '/?scene=still#/conversa/ajustes', size: { width: 390, height: 1900 }, prepare: adjustmentsLoaded },
  { name: 'celular-ajustes-fim', path: '/?scene=still#/conversa/ajustes', size: phone, prepare: adjustmentsLoaded },
  { name: 'mudar', path: '/?scene=still#/conversa/mudar', size: { width: 1440, height: 1200 }, prepare: changingLoaded },
  { name: 'tablet-mudar', path: '/?scene=still#/conversa/mudar', size: tablet, prepare: changingLoaded },
  { name: 'celular-mudar', path: '/?scene=still#/conversa/mudar', size: { width: 390, height: 1500 }, prepare: changingLoaded },
  { name: 'busca-mudar', path: '/?scene=still#/conversas', prepare: seekingSetting },
  { name: 'celular-busca-mudar', path: '/?scene=still#/conversas', size: phone, prepare: seekingSetting },
  // The main pages with the letters at their two larger sizes.
  ...['large', 'larger'].flatMap((letters) =>
    [
      { name: 'inicio', path: '/?scene=still' },
      { name: 'conversa', path: '/?scene=still#/conversa/pix' },
      { name: 'ajustes', path: '/?scene=still#/conversa/ajustes' },
      { name: 'configuracoes', path: '/?scene=still#/configuracoes' },
    ].flatMap((screen) => {
      const setup = (page: Page) => page.addInitScript((size) => localStorage.setItem('letters', size), letters)
      return [
        { ...screen, name: `letras-${letters}-${screen.name}`, setup },
        { ...screen, name: `letras-${letters}-celular-${screen.name}`, size: phone, setup },
      ]
    }),
  ),
  ...conversationMenu(''),
  ...conversationMenu('tablet-', tablet),
  ...conversationMenu('celular-', phone),
  ...panels(''),
  ...panels('tablet-', tablet),
  ...panels('celular-', phone),
  ...browsing(''),
  ...browsing('tablet-', tablet),
  ...browsing('celular-', phone),
  ...preparingScreens(), ...mapScreens(), ...programScreens(), ...awakeScreens(),
  ...botlessScreens(),
  ...contactScreens(),
  { name: 'entrar', path: '/', setup: signedOut, expected: REFUSED_SESSION },
  { name: 'celular-entrar', path: '/', size: phone, setup: signedOut, expected: REFUSED_SESSION },
  ...(['waiting', 'none', 'refused'] as const).flatMap((arrival) => {
    const door = { name: `porta-${arrival}`, path: '/', setup: (page: Page) => signedOut(page, arrival), expected: REFUSED_SESSION }
    return [door, { ...door, name: `celular-${door.name}`, size: phone }]
  }),
  { name: 'pessoas', path: people, prepare: peopleLoaded },
  { name: 'tablet-pessoas', path: people, size: tablet, prepare: peopleLoaded },
  { name: 'celular-pessoas', path: people, size: phone, prepare: peopleLoaded },
  { name: 'pessoas-convite', path: people, prepare: inviting },
  // Who shares the house, as drawn: what is divided, the roles, the link for several and who uses a bot.
  ...[
    { name: 'pessoas-casa', path: house, prepare: showing('O que vocês compartilham') },
    { name: 'pessoas-papeis', path: house, prepare: showing('Papéis') },
    { name: 'pessoas-varias', path: house, prepare: severalLink },
    { name: 'pessoas-papel', path: house, prepare: roleOpened },
    { name: 'quem-usa', path: '/?scene=house#/agentes/dora', prepare: showing('Quem usa Dora') },
  ].flatMap(atEverySize),
  { name: 'so-ve', path: '/?scene=viewer#/conversas' },
  { name: 'celular-so-ve', path: '/?scene=viewer', size: phone },
  { name: 'convite', path: '/#invite=demo', setup: signedOut, prepare: joining, expected: REFUSED_SESSION },
  { name: 'celular-convite', path: '/#invite=demo', size: phone, setup: signedOut, prepare: joining, expected: REFUSED_SESSION },
  { name: 'estados', path: '/?scene=states#/conversas' },
  { name: 'sem-conexao', path: '/?scene=offline#/conversas' },
  { name: 'mudancas', path: '/?scene=still#/conversas', prepare: openChanges },
  { name: 'chamar', path: '/?scene=still#/conversas', prepare: write('Ficou bom. Agora avisa o cliente, @') },
  { name: 'chamar-ninguem', path: '/?scene=still#/conversas', prepare: write('@zeca') },
  { name: 'orientar', path: QUIET, prepare: steering },
  { name: 'tablet-orientar', path: QUIET, size: tablet, prepare: steering },
  { name: 'celular-orientar', path: QUIET, size: phone, prepare: steering },
  { name: 'fim', path: '/?scene=still#/conversa/agenda', prepare: goUp },
  { name: 'fim-pedido', path: '/?scene=still#/conversas', size: { width: 1440, height: 560 }, prepare: goUp },
  { name: 'nova', path: '/?scene=still#/nova', prepare: newConversation },
  { name: 'nova-grupos', path: '/?scene=still#/nova', prepare: savingGroup },
  { name: 'celular-nova-grupos', path: '/?scene=still#/nova', size: phone, prepare: savingGroup },
  { name: 'pastas', path: '/?scene=still#/conversas', prepare: keepingFolders },
  { name: 'celular-pastas', path: '/?scene=still#/conversas', size: phone, prepare: keepingFolders },
  { name: 'nova-chamar', path: '/?scene=still#/nova', prepare: callInDialog },
  { name: 'bot', path: '/?scene=still#/agentes/nina', prepare: form },
  { name: 'bot-novo', path: '/?scene=still#/agentes/novo', prepare: form },
  { name: 'bot-prontos', path: '/?scene=still#/agentes/novo', prepare: readyBots },
  { name: 'tablet-bot-prontos', path: '/?scene=still#/agentes/novo', size: tablet, prepare: readyBots },
  { name: 'celular-bot-prontos', path: '/?scene=still#/agentes/novo', size: phone, prepare: readyBots },
  { name: 'bot-apagar', path: '/?scene=still#/agentes/nina', prepare: removing },
  { name: 'organograma', path: '/?scene=still#/agentes/organograma', prepare: chartLoaded },
  { name: 'tablet-organograma', path: '/?scene=still#/agentes/organograma', size: tablet, prepare: chartLoaded },
  { name: 'celular-organograma', path: '/?scene=still#/agentes/organograma', size: phone, prepare: handoffsListed },
  { name: 'montar', path: '/?scene=still#/agentes/organograma', prepare: opening('Montar uma equipe') },
  { name: 'montar-proposta', path: '/?scene=still#/agentes/organograma', prepare: proposing },
  { name: 'celular-montar', path: '/?scene=still#/agentes', size: phone, prepare: proposing },
  { name: 'repassado', path: '/?scene=team#/conversas' },
  { name: 'celular-repassado', path: '/?scene=team#/conversa/pix', size: phone },
  { name: 'trocar', path: '/?scene=still#/conversas', prepare: projects },
  { name: 'pasta', path: '/?scene=still#/conversas', prepare: folder },
  { name: 'vazia', path: '/?scene=still#/conversas', prepare: emptyProject },
  { name: 'resposta-longa', path: '/?scene=still#/conversa/agenda' },
  { name: 'tablet-conversa', path: '/?scene=still#/conversas', size: tablet },
  { name: 'inicio', path: '/?scene=still' },
  { name: 'tablet-inicio', path: '/?scene=still', size: tablet },
  { name: 'celular-inicio', path: '/?scene=still', size: phone },
  { name: 'celular-conversa', path: '/?scene=still#/conversa/pix', size: phone },
  { name: 'celular-mudancas', path: '/?scene=still#/conversa/pix', size: phone, prepare: openChanges },
  { name: 'celular-chamar', path: '/?scene=still#/conversa/pix', size: phone, prepare: write('Agora avisa o cliente, @') },
  { name: 'celular-fim', path: '/?scene=still#/conversa/agenda', size: phone, prepare: goUp },
  { name: 'celular-nova', path: '/?scene=still#/nova', size: phone, prepare: newConversation },
  { name: 'celular-bots', path: '/?scene=still#/agentes', size: phone },
  { name: 'celular-bot', path: '/?scene=still#/agentes/nina', size: phone, prepare: form },
  { name: 'celular-trocar', path: '/?scene=still#/conversas', size: phone, prepare: projects },
  { name: 'celular-pasta', path: '/?scene=still#/conversas', size: phone, prepare: folder },
  // Learning, taking a bot elsewhere and receiving one, to be compared with their drawing.
  ...[
    { prefix: '', size: undefined },
    { prefix: 'tablet-', size: tablet },
    { prefix: 'celular-', size: phone },
  ].flatMap(({ prefix, size }): Screen[] => [
    { name: `${prefix}aprender`, path: '/?scene=still#/conversa/pix', size, prepare: learning },
    { name: `${prefix}levar`, path: '/?scene=still#/agentes/dora', size, prepare: takingAlong },
    { name: `${prefix}receber`, path: '/?scene=still#/agentes/novo', size, prepare: receiving },
    { name: `${prefix}trazer`, path: '/?scene=still#/agentes/novo', size, prepare: bringingFolder },
  ]),
  { name: 'rotinas', path: '/?scene=still#/rotinas/testes', prepare: form },
  { name: 'rotina-nova', path: '/?scene=still#/rotinas/nova', prepare: form },
  // The rules of a routine and what the bots left for later, to be compared with their drawing.
  ...[
    { name: 'regras', size: undefined },
    { name: 'tablet-regras', size: tablet },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=rules#/rotinas/passagem', setup: atDrawingHour, prepare: form })),
  { name: 'celular-regras', path: '/?scene=rules#/rotinas/passagem', size: phone, setup: atDrawingHour, prepare: rulesShown },
  ...[
    { name: 'retomadas', size: undefined },
    { name: 'celular-retomadas', size: phone },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=rules#/rotinas', setup: atDrawingHour, prepare: waitsShown })),
  // Who comes back after long, and what is offered once something is linked.
  ...[
    { name: 'voltar', path: '/?scene=away', prepare: appears('heading', 'Continuo com as rotinas?') },
    { name: 'email-ligado', path: '/?scene=day#/email', prepare: linking('E-mail conectado') },
    { name: 'agenda-ligada', path: '/?scene=day#/agenda', prepare: linking('Agenda conectada') },
  ].flatMap(atEverySize),
  // What is watched and compared, to be compared with the drawings.
  ...[
    { name: 'de-olho', path: '/?scene=watch#/rotinas', prepare: watchesShown },
    { name: 'quando-muda', path: '/?scene=watch#/conversa/viagem', prepare: newsShown },
    { name: 'arquivo-aberto', path: '/?scene=watch#/conversa/viagem', setup: comparisonFile, prepare: comparisonOpened },
    { name: 'vigiar-algo', path: '/?scene=watch#/rotinas', prepare: watching },
  ].flatMap((screen): Screen[] =>
    [
      { ...screen, size: undefined },
      { ...screen, name: `tablet-${screen.name}`, size: tablet },
      { ...screen, name: `celular-${screen.name}`, size: phone },
    ].map((one) => ({ ...one, setup: one.setup ?? atDrawingHour })),
  ),
  { name: 'rotina-endereco', path: '/?scene=still#/rotinas/site', prepare: opening('Criar novo endereço') },
  { name: 'rotina-segredo', path: '/?scene=still#/rotinas/site', prepare: newAddress },
  { name: 'tablet-rotinas', path: '/?scene=still#/rotinas/testes', size: tablet, prepare: form },
  { name: 'celular-rotinas', path: '/?scene=still#/rotinas', size: phone },
  { name: 'celular-rotina', path: '/?scene=still#/rotinas/testes', size: phone, prepare: form },
  { name: 'fluxos', path: '/?scene=still#/fluxos/publicar', prepare: appears('textbox', 'Nome do fluxo') },
  { name: 'celular-fluxos', path: '/?scene=still#/fluxos', size: phone, prepare: appears('heading', 'Fluxos') },
  { name: 'celular-fluxo', path: '/?scene=still#/fluxos/publicar', size: phone, prepare: appears('textbox', 'Nome do fluxo') },
  { name: 'fluxo-junto', path: '/?scene=together#/fluxos/festa', prepare: choosingJoinedStep },
  { name: 'celular-fluxo-junto', path: '/?scene=together#/fluxos/festa', size: phone, prepare: choosingJoinedStep },
  { name: 'fluxo-versoes', path: '/?scene=together#/fluxos/festa', prepare: opening('Versões') },
  { name: 'celular-fluxo-versoes', path: '/?scene=together#/fluxos/festa', size: phone, prepare: opening('Versões') },
  { name: 'fluxo-cada-item', path: '/?scene=together#/fluxos/mes', prepare: askingForEach },
  { name: 'celular-fluxo-cada-item', path: '/?scene=together#/fluxos/mes', size: phone, prepare: askingForEach },
  { name: 'fluxo-lista', path: '/?scene=trouble#/fluxos/clientes', prepare: appears('button', 'Parar') },
  { name: 'fluxo-falhou', path: '/?scene=trouble#/fluxos/salao', prepare: appears('button', 'Seguir sem este passo') },
  { name: 'fluxo-atrasou', path: '/?scene=trouble#/fluxos/comida', prepare: appears('button', 'Dar mais 1 hora') },
  { name: 'celular-fluxo-falhou', path: '/?scene=trouble#/fluxos/salao', size: phone, prepare: appears('button', 'Seguir sem este passo') },
  { name: 'fluxo-correndo', path: '/?scene=still#/fluxos/publicar', prepare: followingFlow },
  { name: 'celular-fluxo-correndo', path: '/?scene=still#/fluxos/publicar', size: phone, prepare: followingFlow },
  // A flow that begins by a form, to be compared with the drawing of Formulário.
  ...[
    { name: 'fluxo-comeca', path: '/?scene=form#/fluxos/bolo', prepare: choosingStart },
    { name: 'fluxo-formulario', path: '/?scene=form#/fluxos/bolo', prepare: editingForm },
    { name: 'formulario-chegou', path: '/?scene=form#/conversa/bolo', prepare: appears('heading', 'Pedido de bolo, de Bia') },
  ].flatMap((screen): Screen[] => [screen, { ...screen, name: `celular-${screen.name}`, size: phone }]),
  { name: 'memoria', path: '/?scene=still#/memoria', prepare: pageLoaded },
  { name: 'tablet-memoria', path: '/?scene=still#/memoria', size: tablet, prepare: pageLoaded },
  { name: 'celular-memoria', path: '/?scene=still#/memoria', size: phone, prepare: appears('heading', 'Nina solicita: guardar') },
  { name: 'celular-memoria-pagina', path: '/?scene=still#/memoria/pagamento', size: phone, prepare: pageLoaded },
  { name: 'memoria-nova', path: '/?scene=still#/memoria/nova', prepare: appears('textbox', 'Título') },
  { name: 'memoria-versoes', path: '/?scene=still#/memoria/pagamento', prepare: opening('Versões') },
  { name: 'memoria-notas', path: '/?scene=still#/memoria/notas/nina', prepare: appears('heading', 'Notas de Nina') },
  { name: 'skills', path: '/?scene=still#/skills/pagamento', prepare: suggestionLoaded },
  { name: 'skills-lista', path: '/?scene=still#/skills', prepare: appears('heading', 'Skills') },
  { name: 'skills-achados', path: '/?scene=tidy#/skills', prepare: appears('heading', 'Nenhum bot usa') },
  { name: 'celular-skills-achados', path: '/?scene=tidy#/skills', size: phone, prepare: appears('heading', 'Nenhum bot usa') },
  { name: 'tablet-skills', path: '/?scene=still#/skills', size: tablet, prepare: appears('heading', 'Skills') },
  { name: 'tablet-skill', path: '/?scene=still#/skills/pagamento', size: tablet, prepare: suggestionLoaded },
  { name: 'celular-skills', path: '/?scene=still#/skills', size: phone, prepare: appears('heading', 'Skills') },
  { name: 'celular-skill', path: '/?scene=still#/skills/pagamento', size: phone, prepare: suggestionLoaded },
  { name: 'skill-nova', path: '/?scene=still#/skills/nova', prepare: appears('textbox', 'Nome') },
  { name: 'skill-abrir', path: '/?scene=still#/skills/pagamento/abrir', prepare: appears('textbox', 'Nome') },
  { name: 'celular-skill-mudar', path: '/?scene=still#/skills/pagamento/mudar', size: phone, prepare: appears('textbox', 'Texto') },
  { name: 'skills-importar', path: '/?scene=still#/skills', prepare: importing },
  { name: 'skills-vazia', path: '/?scene=first#/skills', prepare: appears('heading', 'Skills') },
  { name: 'config', path: '/?scene=still#/configuracoes/aparencia', prepare: settingsLoaded },
  { name: 'tablet-config', path: '/?scene=still#/configuracoes/aparencia', size: tablet, prepare: settingsLoaded },
  { name: 'celular-config', path: '/?scene=still#/configuracoes/aparencia', size: phone, prepare: settingsLoaded },
  { name: 'config-entrada', path: '/?scene=still#/configuracoes', prepare: appears('heading', 'Pessoais') },
  { name: 'celular-config-entrada', path: '/?scene=still#/configuracoes', size: phone, prepare: appears('heading', 'Pessoais') },
  ...[
    { name: 'config-ferramentas', size: undefined },
    { name: 'tablet-config-ferramentas', size: tablet },
    { name: 'celular-config-ferramentas', size: phone },
  ].flatMap(({ name, size }): Screen[] =>
    Object.entries({ '': undefined, '-escolher': picking, '-instalar': consenting, '-instalando': installing, '-sua': tried }).map(([state, prepare]) => ({
      name: `${name}${state}`,
      path: '/?scene=still#/configuracoes/ferramentas',
      size,
      // On a phone the group is named by the screen and, unseen, by its only card.
      prepare: prepare ?? (async (page: Page) => expect(page.getByRole('heading', { level: 2, name: 'Outras ferramentas' })).toBeVisible()),
    })),
  ),
  ...(['modelos', 'servicos', 'limite', 'avisos', 'conectores', 'cofre', 'backup', 'acesso', 'lugar'] as const).map(
    (group): Screen => ({ name: `celular-config-${group}`, path: `/?scene=still#/configuracoes/${group}`, size: phone }),
  ),
  // People working together, on each size the drawing has.
  ...[
    { name: 'f535-f536-equipe', path: 'quadro/festa/partes', prepare: appears('button', 'Pedir ajuste') },
    { name: 'f537-uso', path: 'uso', prepare: async (page: Page) => page.getByRole('button', { name: 'Mudar limites' }).scrollIntoViewIfNeeded() },
    { name: 'f537-limites', path: 'uso', prepare: opening('Mudar limites') },
    { name: 'f538-pedido', path: 'configuracoes/pessoas', prepare: appears('button', 'Liberar acesso') },
  ].flatMap(({ name, path, prepare }): Screen[] =>
    [
      { name, path: `/?scene=crew#/${path}`, prepare },
      { name: `celular-${name}`, path: `/?scene=crew#/${path}`, size: phone, prepare },
    ],
  ),
  { name: 'f538-espera', path: '/?scene=waiting#/', prepare: appears('heading', 'Solicitação enviada') },
  { name: 'celular-f538-espera', path: '/?scene=waiting#/', size: phone, prepare: appears('heading', 'Solicitação enviada') },
  // A request that was declined or ran out, and the window where a part is handed in.
  ...[
    {
      name: 'f538-encerrada',
      path: '/?scene=waiting#/',
      setup: (page: Page) => page.route('**/session', (route) => route.fulfill({ status: 401 })),
      prepare: (page: Page) => expect(page.getByRole('heading', { name: 'A solicitação foi encerrada' })).toBeVisible({ timeout: 15_000 }),
      expected: REFUSED_SESSION,
    },
    { name: 'f536-entrega', path: '/?scene=crew#/quadro/feira/partes', prepare: handingIn },
  ].flatMap((screen): Screen[] => [screen, { ...screen, name: `celular-${screen.name}`, size: phone }]),
  { name: 'busca', path: '/?scene=still#/conversas', prepare: searching },
  { name: 'tablet-busca', path: '/?scene=still#/conversas', size: tablet, prepare: searching },
  { name: 'celular-busca', path: '/?scene=still#/conversas', size: phone, prepare: searching },
  { name: 'uso', path: '/?scene=still#/uso', prepare: usageLoaded },
  { name: 'tablet-uso', path: '/?scene=still#/uso', size: tablet, prepare: usageLoaded },
  { name: 'celular-uso', path: '/?scene=still#/uso', size: phone, prepare: usageListed },
  ...[
    { name: 'contas-limites', path: '/?scene=still#/uso', prepare: limitsWindow },
    { name: 'tablet-contas-limites', path: '/?scene=still#/uso', size: tablet, prepare: limitsWindow },
    { name: 'celular-contas-limites', path: '/?scene=still#/limites', size: phone, prepare: appears('heading', 'Gemini') },
    { name: 'celular-contas-limites-fim', path: '/?scene=still#/limites', size: phone, prepare: limitsEnd },
    { name: 'uso-origem', path: '/?scene=still#/uso', prepare: sourcesShown },
    { name: 'celular-uso-origem', path: '/?scene=still#/uso', size: phone, prepare: sourcesShown },
    { name: 'config-aperto', path: '/?scene=still#/configuracoes/limite', prepare: appears('heading', 'Limite de todos') },
    { name: 'config-parte', path: '/?scene=still#/configuracoes/provedores', prepare: opening('Mudar a parte guardada') },
    { name: 'config-reserva', path: '/?scene=still#/configuracoes/provedores', prepare: opening('Mudar a reserva') },
    { name: 'config-limite-dia', path: '/?scene=still#/configuracoes/provedores', prepare: opening('Mudar limite') },
  ].map((screen): Screen => ({ ...screen, setup: limitsDay })),
  { name: 'apps', path: '/?scene=still#/apps' },
  // As the drawing has it, with one of them already put.
  { name: 'prontos', path: '/?scene=still#/prontos/bots', prepare: readyPut },
  { name: 'tablet-prontos', path: '/?scene=still#/prontos/bots', size: tablet, prepare: readyPut },
  { name: 'celular-prontos', path: '/?scene=still#/prontos/bots', size: phone, prepare: readyPut },
  { name: 'pronto-bot', path: '/?scene=still#/prontos/bots', prepare: opening('Adicionar Viagens') },
  { name: 'celular-pronto-fluxo', path: '/?scene=still#/prontos/rotinas', size: phone, prepare: opening('Adicionar Responder clientes') },
  // The store as its drawings have it: the front, the whole list and the page of a service in each state.
  ...[
    { name: 'loja', path: '', prepare: (page: Page) => expect(page.getByRole('region', { name: 'Destaque da semana' }).getByRole('heading')).toBeVisible() },
    { name: 'loja-servicos', path: '/servicos', prepare: appears('heading', 'Tarefas e notas') },
    { name: 'loja-antes', path: '/servicos', prepare: opening(/^Canva/) },
    { name: 'loja-ligado', path: '/servicos', prepare: opening(/^Mercado Pago/) },
    { name: 'loja-encerrado', path: '/servicos', prepare: opening(/^Todoist/) },
    // Adding one's own is of the advanced mode, which the store's demo is not in.
    { name: 'loja-adicionar', path: '/servicos', prepare: opening('Adicionar o seu'), scene: 'still' },
  ].flatMap(({ name, path, prepare, scene = 'store' }): Screen[] => {
    const shot = { path: `/?scene=${scene}#/prontos${path}`, prepare, setup: atDrawingHour }
    return [
      { ...shot, name },
      { ...shot, name: `celular-${name}`, size: phone },
    ]
  }),
  // Each service that asks for a registration, before it and once everything is linked.
  ...[
    { name: 'google', opened: /^Google/ },
    { name: 'github', opened: /^GitHub Código/ },
    { name: 'slack', opened: /^Slack/ },
    { name: 'discord', opened: /^Discord/ },
    { name: 'onepassword', opened: /^1Password/ },
    { name: 'bitwarden', opened: /^Bitwarden/ },
    { name: 'protonpass', opened: /^Proton Pass/ },
    { name: 'composio', opened: /^Composio/ },
    { name: 'zapier', opened: /^Zapier/ },
  ].flatMap(({ name, opened }): Screen[] =>
    [
      { name: `loja-${name}-falta`, scene: 'store' },
      { name: `loja-${name}-ligado`, scene: 'registered' },
    ].flatMap((state): Screen[] => {
      const shot = { path: `/?scene=${state.scene}#/prontos/servicos`, prepare: opening(opened), setup: atDrawingHour }
      return [
        { ...shot, name: state.name },
        { ...shot, name: `celular-${state.name}`, size: phone },
      ]
    }),
  ),
  // The bot just registered, its chat to be linked by the number it sent, and a wrong one tapped.
  ...[
    { name: 'vincular-discord', path: '/?scene=store#/prontos/servicos', linking: linkingDiscord, tapped: undefined },
    { name: 'vincular-discord-errado', path: '/?scene=store#/prontos/servicos', linking: linkingDiscord, tapped: '23' },
    { name: 'vincular-slack', path: '/?scene=still#/configuracoes/avisos', linking: linkingSlack, tapped: undefined },
  ].flatMap(({ name, path, linking, tapped }): Screen[] => {
    const prepare = async (page: Page) => {
      const chat = await linking(page)
      if (tapped) await chat.getByRole('button', { name: tapped, exact: true }).click()
    }
    const shot = { path, prepare, setup: atDrawingHour }
    return [
      { ...shot, name },
      { ...shot, name: `celular-${name}`, size: phone },
    ]
  }),
  { name: 'tablet-apps', path: '/?scene=still#/apps', size: tablet },
  { name: 'celular-apps', path: '/?scene=still#/apps', size: phone },
  { name: 'celular-conversas', path: '/?scene=still#/conversas', size: phone },
  { name: 'config-conta', path: '/?scene=still#/configuracoes/provedores', prepare: opening('Adicionar conta') },
  { name: 'config-servico', path: '/?scene=still#/configuracoes/provedores', prepare: opening('Novo serviço') },
  { name: 'limites', path: '/?scene=limits#/conversas' },
  { name: 'celular-limites', path: '/?scene=limits#/conversa/pix', size: phone },
  { name: 'config-conector', path: '/?scene=still#/configuracoes/conectores', prepare: opening('Adicionar o seu') },
  ...[
    { name: 'config-entrar', size: undefined },
    { name: 'tablet-config-entrar', size: tablet },
    { name: 'celular-config-entrar', size: phone },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=still#/configuracoes/conectores', prepare: signingIn })),
  ...[
    { name: 'consulta-escolher', size: undefined, prepare: looking('O bot apenas consulta') },
    { name: 'celular-consulta-escolher', size: phone, prepare: looking('O bot apenas consulta') },
    { name: 'consulta-chave', size: undefined, prepare: looking('O que o bot pode ver', /^Hostinger/) },
    { name: 'consulta-recusada', size: undefined, prepare: looking('recusou esta chave', /^Hostinger/, 'chave-errada') },
    { name: 'consulta-parte', size: undefined, prepare: looking('3 de 4 funcionam', /^Hostinger/, 'chave-parcial') },
    { name: 'celular-consulta-parte', size: phone, prepare: looking('3 de 4 funcionam', /^Hostinger/, 'chave-parcial') },
    { name: 'consulta-outro', size: undefined, prepare: looking('O que ler', /^Outro serviço/) },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=still#/configuracoes/conectores' })),
  { name: 'config-conector-conta', path: '/?scene=still#/configuracoes/conectores', prepare: opening(/^GitHub \d+ ferramentas/) },
  { name: 'config-segredo', path: '/?scene=still#/configuracoes/dados', prepare: opening('Guardar chave') },
  { name: 'config-limite', path: '/?scene=still#/configuracoes/provedores', prepare: opening('Mudar limite') },
  ...[
    { name: 'config-telegram', size: undefined },
    { name: 'tablet-config-telegram', size: tablet },
    { name: 'celular-config-telegram', size: phone },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=still#/configuracoes/avisos', prepare: telegram })),
  // Telegram by one touch, in the simple mode: before the link, with it, and on the phone.
  { name: 'config-telegram-apagar', path: '/?scene=ties#/configuracoes/aparencia', prepare: oneTouch },
  { name: 'config-telegram-um-toque', path: '/?scene=ties#/configuracoes/aparencia', prepare: linkingBot },
  { name: 'celular-config-telegram-um-toque', path: '/?scene=ties#/configuracoes/aparencia', size: phone, prepare: linkingBot },
  { name: 'config-telegram-ainda-nao', path: '/?scene=day#/configuracoes/avisos', prepare: async (page) => void (await disconnectTelegram(page)) },
  { name: 'config-whatsapp', path: '/?scene=still#/configuracoes/avisos', prepare: linkingNumber },
  { name: 'celular-config-whatsapp', path: '/?scene=still#/configuracoes/avisos', size: phone, prepare: linkingNumber },
  // The way into the settings and each of its sections, and the search.
  ...['', 'perfil', 'aparencia', 'avisos', 'sugestoes', 'permissoes', 'dados', 'dispositivos', 'provedores', 'bots', 'pessoas', 'servidor'].flatMap((section): Screen[] => {
    const shot = { path: `/?scene=still&called=Casa#/configuracoes${section && `/${section}`}`, setup: atDrawingHour }
    const name = `f805-${section || 'entrada'}`
    return [
      { ...shot, name },
      { ...shot, name: `celular-${name}`, size: phone },
    ]
  }),
  // The sections of the settings in the state their drawing shows them in.
  ...[
    { section: '', query: 'scene=day&called=Casa&program=new' },
    { section: 'servidor', query: 'scene=still&called=Casa&program=new' },
    { section: 'aparencia', query: 'scene=still&called=Casa&voice=on' },
    { section: 'sugestoes', query: 'scene=day&called=Casa' },
    // The line around the card the address asks for is gone before the picture.
    { section: 'avisos', query: 'scene=still&called=Casa', prepare: (page: Page) => expect(page.getByRole('region', { name: 'Notificar sobre' })).toHaveCSS('outline-style', 'none') },
  ].flatMap(({ section, query, prepare }): Screen[] => {
    const shot = { path: `/?${query}#/configuracoes${section && `/${section}`}`, setup: atDrawingHour, prepare }
    const name = `f219-${section || 'entrada'}`
    return [
      { ...shot, name },
      { ...shot, name: `celular-${name}`, size: phone },
    ]
  }),
  ...[
    { name: 'f805-busca', size: undefined },
    { name: 'celular-f805-busca', size: phone },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=still&called=Casa#/configuracoes', prepare: (page) => page.getByRole('searchbox', { name: 'Buscar nas configurações' }).fill('som') })),
  ...[
    { name: 'config-reiniciar', section: 'servidor', prepare: opening('Reiniciar') },
    { name: 'config-ritmo', section: 'bots', prepare: opening('Mudar quantos ao mesmo tempo') },
    { name: 'config-padrao', section: 'provedores', prepare: opening('Ver: Alterar arquivos') },
  ].flatMap(({ name, section, prepare }): Screen[] => {
    const path = `/?scene=still#/configuracoes/${section}`
    return [
      { name, path, prepare },
      { name: `celular-${name}`, path, size: phone, prepare },
    ]
  }),
  ...[
    { name: 'origens', size: undefined },
    { name: 'tablet-origens', size: tablet },
    { name: 'celular-origens', size: phone },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=sources#/conversa/pix', setup: atDrawingHour, prepare: (page) => expect(page.getByText('Reajuste do aluguel')).toBeVisible() })),
  ...everySize.flatMap(({ name, size }): Screen[] => [
    { name: `${name}lembrou`, path: '/?scene=remembered#/conversa/pix', size, setup: atDrawingHour, prepare: appears('button', 'Lembrou de 2 coisas') },
    { name: `${name}lembrou-aberto`, path: '/?scene=remembered#/conversa/pix', size, setup: atDrawingHour, prepare: pressed('Lembrou de 2 coisas') },
    { name: `${name}lembrou-corrigir`, path: '/?scene=remembered#/conversa/pix', size, setup: atDrawingHour, prepare: correctingFromAnswer },
    { name: `${name}guardar-exemplo`, path: '/?scene=remembered#/conversa/pix', size, setup: atDrawingHour, prepare: keepingExample },
    { name: `${name}habilidade-anexos`, path: '/?scene=quote#/skills/orcamento/mudar', size, prepare: attachments },
    { name: `${name}habilidade-exemplos`, path: '/?scene=quote#/skills/orcamento', size, prepare: examplesShown },
    { name: `${name}habilidade-prova`, path: '/?scene=quote#/skills/orcamento', size, prepare: proving },
  ]),
  ...anywhereScreens(),
  ...careScreens(),
  ...serverScreens(),
  ...elsewhereScreens(),
  ...voiceScreens(),
  ...notingScreens(),
  ...siteScreens(),
  ...bookingScreens(),
  ...payingScreens(),
  ...callScreens(),
  ...(
    [
      { name: 'sobre', path: '', prepare: aboutLoaded },
      { name: 'tablet-sobre', path: '', size: tablet, prepare: aboutLoaded },
      { name: 'celular-sobre', path: '', size: phone, prepare: aboutLoaded },
      { name: 'celular-sobre-menu', path: '', size: phone, prepare: rowMenu('Prefere hotel perto da praia') },
      { name: 'sobre-arrumar', path: '', prepare: pressed(/^Mais$/, 'Organizar a memória') },
      { name: 'sobre-corrigir', path: '', prepare: correcting },
      { name: 'celular-sobre-corrigir', path: '', size: phone, prepare: correcting },
      { name: 'sobre-trazer', path: '', prepare: pasting },
      { name: 'sobre-trazer-veio', path: '', prepare: reviewing },
      { name: 'sobre-documentos', path: '/documentos', prepare: kept('Contrato do aluguel') },
      { name: 'celular-sobre-documentos', path: '/documentos', size: phone, prepare: kept('Contrato do aluguel') },
      { name: 'sobre-esquecidas', path: '/esquecidas', prepare: kept('Queria aprender violão') },
      { name: 'celular-sobre-esquecidas', path: '/esquecidas', size: phone, prepare: kept('Queria aprender violão') },
      { name: 'celular-sobre-sem-memoria', path: '', size: phone, prepare: unkept },
      { name: 'sobre-sem-memoria', path: '', prepare: unkept },
    ] satisfies Screen[]
  ).map((screen): Screen => ({ ...screen, path: `/?scene=day#/sobre${screen.path}`, setup: atDrawingHour })),
]

/** The pages of the bots, in the drawings' day, and the link to look at one. */
const pagesShown = (name: string, address: string, more: Partial<Screen> = {}): Screen => ({ name, path: `/?scene=pages${address}`, setup: atDrawingHour, ...more })
const titled = appears('heading', 'Viagem para Recife')
const dialogOf = (button: string, name: string) => async (page: Page) => {
  await press(page, button)
  await appears('dialog', name)(page)
}

screens.push(
  pagesShown('paginas', '#/paginas/viagem', { prepare: titled }),
  pagesShown('tablet-paginas', '#/paginas/viagem', { size: tablet, prepare: titled }),
  pagesShown('celular-paginas', '#/paginas', { size: phone }),
  pagesShown('celular-pagina', '#/paginas/viagem', { size: phone, prepare: titled }),
  pagesShown('paginas-mudar', '#/paginas/viagem', { prepare: dialogOf('Mudar aqui: Dias', 'Mudar aqui') }),
  pagesShown('paginas-botao', '#/paginas/viagem', { prepare: dialogOf('Atualizar preços', 'Atualizar os preços?') }),
  pagesShown('paginas-link', '#/paginas/viagem', {
    prepare: async (page) => {
      await dialogOf('Compartilhar', 'Compartilhar esta página')(page)
      await page.getByRole('switch', { name: /Link para ver/ }).check()
      await expect(page.getByRole('textbox', { name: 'Link' })).toBeVisible()
    },
  }),
  pagesShown('paginas-feito', '#/agentes/rui/feito', { prepare: appears('heading', 'Rui') }),
  pagesShown('paginas-lista-conversa', '#/conversa/casa', { prepare: (page: Page) => expect(page.getByRole('button', { name: 'Pronto, 2 marcados' })).toBeVisible() }),
  pagesShown('paginas-grafico-conversa', '#/conversa/luz', { prepare: (page: Page) => expect(page.getByRole('button', { name: 'Guardar como página' })).toBeVisible() }),
  { name: 'paginas-vazia', path: '/?scene=still#/paginas' },
  { name: 'paginas-publica', path: '/p/demo', setup: (page) => publicCopy(page), prepare: titled },
  { name: 'celular-paginas-publica', path: '/p/demo', size: phone, setup: (page) => publicCopy(page), prepare: titled },
)

/** What can be done with a message, as its drawing shows it. */
const talk = (name: string, conversation: string, more: Partial<Screen> = {}): Screen => ({
  name,
  path: `/?scene=talk#/conversa/${conversation}`,
  setup: atDrawingHour,
  expected: /Failed to load resource/,
  ...more,
})
const linkShown = (page: Page) => expect(page.getByRole('link', { name: /Boa Viagem/ })).toBeVisible()
const messageMenu = async (page: Page) => {
  await chooseIn(page, messageOf(page, 'd1'), 'Reagir com 👍')
  await messageOf(page, 'd1').getByRole('button', { name: 'Opções da mensagem' }).click()
  await expect(page.getByRole('button', { name: 'Responder a esta' })).toBeVisible()
}
const quoting = async (page: Page) => {
  await chooseIn(page, messageOf(page, 'v2'), 'Responder a esta')
  await write('Quanto dá a diferença com café?')(page)
}
const stopping = async (page: Page) => {
  await write('Só o hotel, sem passagem')(page)
  await expect(page.getByRole('button', { name: 'Parar e enviar este' })).toBeVisible()
}

screens.push(
  ...[
    { name: 'conversa-acoes', size: undefined },
    { name: 'tablet-conversa-acoes', size: tablet },
    { name: 'celular-conversa-acoes', size: phone },
  ].map(({ name, size }) => talk(name, 'viagem', { size, prepare: linkShown })),
  talk('conversa-menu-mensagem', 'dentista', { prepare: messageMenu }),
  talk('celular-conversa-menu-mensagem', 'dentista', { size: phone, prepare: messageMenu }),
  talk('conversa-citar', 'viagem', { prepare: quoting }),
  talk('celular-conversa-citar', 'viagem', { size: phone, prepare: quoting }),
  talk('conversa-parar-mandar', 'precos', { prepare: stopping }),
  talk('celular-conversa-parar-mandar', 'precos', { size: phone, prepare: stopping }),
)

/** Looking after the bots, with what the drawings show of it. */
const careMenu = (item: string) => async (page: Page) => {
  await press(page, 'Mais sobre seus bots')
  // The mission has a button of the same name.
  await contacts(page).getByRole('button', { name: item, exact: true }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
}
const retireDialog = async (page: Page) => {
  await page.getByRole('button', { name: 'Mais', exact: true }).click()
  await press(page, 'Aposentar')
  await expect(page.getByRole('dialog')).toContainText('Quem cuida')
}
screens.push(
  ...[
    { name: 'equipe-missao', path: '#/conversa/mudanca', prepare: (page: Page) => expect(page.getByRole('region', { name: 'Missão: Mudar de casa' })).toBeVisible() },
    { name: 'equipe-porque', path: '#/conversa/promocoes', prepare: (page: Page) => expect(page.getByText('Arquiva o que é propaganda')).toBeVisible() },
    { name: 'equipe-pausar', path: '#/conversa/mudanca', prepare: careMenu('Pausar') },
    { name: 'equipe-mudar-varios', path: '#/conversa/mudanca', prepare: careMenu('Mudar vários') },
    { name: 'equipe-aposentar', path: '#/agentes/rui', prepare: retireDialog },
    { name: 'tablet-equipe-pausar', path: '#/conversa/mudanca', size: tablet, prepare: careMenu('Pausar') },
    { name: 'celular-equipe', path: '#/conversas', size: phone, prepare: (page: Page) => expect(page.getByText('2 bots ocultos')).toBeVisible() },
    { name: 'celular-equipe-pausar', path: '#/conversas', size: phone, prepare: careMenu('Pausar') },
    { name: 'celular-equipe-aposentar', path: '#/agentes/rui', size: phone, prepare: retireDialog },
  ].map((screen): Screen => ({ ...screen, path: `/?scene=care${screen.path}`, setup: atDrawingHour })),
)

/** What is inside a conversation and what a bot keeps there, as their drawings show it. */
const nameMenu = async (page: Page) => {
  await nameButton(page).click()
  await expect(page.getByRole('button', { name: /^Modelo / })).toBeVisible()
}
const modelList = async (page: Page) => {
  const models = await openModels(page)
  await expect(models.getByRole('radio', { name: /^Opus/ })).toBeEnabled()
}
const modelChanged = async (page: Page) => {
  await modelList(page)
  await page.getByRole('radio', { name: /^Opus/ }).check()
  // The models close, and on a computer the menu they hang beside closes after.
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await expect(page.getByText('Nina agora usa')).toBeVisible()
}
const modelModes = async (page: Page) => {
  await modelList(page)
  await page.getByRole('radio', { name: 'Codex' }).check()
  await page.getByRole('radio', { name: /^GPT-5.6 Sol/ }).check()
  await page.getByRole('switch', { name: /^Ultra/ }).check()
  await expect(page.getByRole('radio', { name: 'Máximo' })).toBeChecked()
}
const plusMenu = async (page: Page) => {
  await press(page, 'Anexar arquivo')
  await expect(page.getByRole('button', { name: /^Espaço da conversa/ })).toBeVisible()
}
const inPlus = (name: string | RegExp) => async (page: Page) => {
  await plusMenu(page)
  await press(page, name)
  await expect(page.getByRole('dialog')).toBeVisible()
}
const askedApart = async (page: Page) => {
  const aside = await askApart(page, 'Ela atende por convênio?')
  await expect(aside.getByRole('button', { name: 'Incluir na conversa' })).toBeVisible()
}
const botDetails = async (page: Page) => {
  const phoneSized = page.viewportSize()!.width < 820
  await nameMenu(page)
  await press(page, phoneSized ? 'Detalhes' : 'Detalhes de Nina')
  await expect(page.getByRole('button', { name: 'Avisar sobre Somente aprovações' })).toBeVisible()
}

screens.push(
  ...[
    { name: 'conversa-por-dentro', path: 'conversa/dentista' },
    { name: 'conversa-assuntos', path: 'conversa/dentista', prepare: nameMenu },
    { name: 'conversa-modelo', path: 'conversa/dentista', prepare: modelList },
    { name: 'conversa-modelo-depois', path: 'conversa/dentista', prepare: modelChanged },
    { name: 'conversa-modelo-modos', path: 'conversa/dentista', prepare: modelModes },
    { name: 'conversa-mais', path: 'conversa/dentista', prepare: plusMenu },
    { name: 'conversa-usar', path: 'conversa/dentista', prepare: inPlus('Usar habilidade ou app') },
    { name: 'conversa-espaco', path: 'conversa/dentista', prepare: inPlus(/^Espaço da conversa/) },
    { name: 'conversa-a-parte', path: 'conversa/dentista', prepare: askedApart },
    { name: 'conversa-fixadas', path: 'fixadas/dentista', prepare: appears('heading', 'Fixadas') },
    { name: 'conversa-acontecido', path: 'conversa/contas', prepare: (page: Page) => expect(page.getByText('Processado em')).toBeVisible() },
    { name: 'assuntos', path: 'assuntos/nina', prepare: (page: Page) => expect(page.getByRole('heading', { name: 'Assuntos', level: 1 })).toBeVisible() },
    { name: 'bot-detalhes', path: 'conversa/dentista', prepare: botDetails },
    { name: 'tabelas', path: 'tabelas/nina', prepare: (page: Page) => expect(page.getByRole('link', { name: /Gastos da casa/ })).toBeVisible() },
    { name: 'tabela', path: 'tabela/gastos', prepare: (page: Page) => expect(page.getByRole('cell', { name: 'Internet' })).toBeVisible() },
  ].flatMap((screen): Screen[] => {
    const shown = { ...screen, path: `/?scene=inside#/${screen.path}`, setup: atCareHour }
    return [shown, { ...shown, name: `celular-${screen.name}`, size: phone }]
  }),
  ...[
    { name: 'tablet-conversa-modelo', prepare: modelList },
    { name: 'tablet-bot-detalhes', prepare: botDetails },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=inside#/conversa/dentista', setup: atCareHour, size: tablet })),
)

/** Why a routine's answer was told, asked in its menu, and a notice tried in the places it goes. */
const whyAsked = async (page: Page) => {
  await chooseIn(page, messageOf(page, 't2'), 'Por que este aviso')
  await expect(page.getByRole('button', { name: 'Não avise de Contas da semana' })).toBeVisible()
}
const noticeTried = async (page: Page) => {
  await press(page, 'Testar')
  const arrived = page.getByText('Chegou: este navegador.')
  await arrived.scrollIntoViewIfNeeded()
  await expect(arrived).toBeVisible()
}
screens.push(
  ...[
    { name: 'aviso-por-que', path: '/?scene=inside#/conversa/contas', prepare: whyAsked },
    { name: 'aviso-de-teste', path: '/?scene=still#/configuracoes/avisos', prepare: noticeTried },
  ].flatMap((screen): Screen[] => [
    { ...screen, setup: atCareHour },
    { ...screen, name: `celular-${screen.name}`, setup: atCareHour, size: phone },
  ]),
)

/** The meeting of a group: marked, going on and ended, as the drawings show it. */
const marked = (page: Page) => expect(page.getByText('Lia montou com o que ficou aberto na semana.')).toBeVisible()
const going = async (page: Page) => {
  await marked(page)
  await press(page, 'Começar agora')
  await expect(page.getByText('Próximos passos').or(page.getByRole('button', { name: 'Ver a pauta' })).first()).toBeVisible()
}
const held = async (page: Page) => {
  await going(page)
  await press(page, 'Encerrar')
  await expect(page.getByRole('button', { name: 'Adicionar 3 ao Quadro' })).toBeVisible()
}
screens.push(
  ...[
    { name: 'reuniao-marcar', prepare: marked },
    { name: 'tablet-reuniao-marcar', size: tablet, prepare: marked },
    { name: 'celular-reuniao-marcar', size: phone, prepare: marked },
    {
      name: 'reuniao-assunto',
      prepare: async (page: Page) => {
        await marked(page)
        await page.getByRole('button', { name: /Vendas da semana/ }).last().click()
        await expect(page.getByRole('dialog', { name: 'Assunto' })).toBeVisible()
      },
    },
    { name: 'reuniao', prepare: going },
    { name: 'tablet-reuniao', size: tablet, prepare: going },
    { name: 'celular-reuniao', size: phone, prepare: going },
    {
      name: 'celular-reuniao-pauta',
      size: phone,
      prepare: async (page: Page) => {
        await going(page)
        await press(page, 'Ver a pauta')
        await expect(page.getByRole('dialog', { name: 'Pauta' })).toBeVisible()
      },
    },
    { name: 'ata', prepare: held },
    { name: 'tablet-ata', size: tablet, prepare: held },
    { name: 'celular-ata', size: phone, prepare: held },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=meet#/reuniao/loja', setup: atMeetingDay })),
)

/** The same meeting by voice, with who speaks in the middle. */
const speaking = async (page: Page) => {
  await marked(page)
  await press(page, 'Começar agora')
  await expect(page.getByText('Sugiro comprar para duas semanas, não para o mês.')).toBeVisible()
  // Once the first sentence was said, so that every picture is of the same moment.
  await expect(page.getByText('O café acaba na quarta.')).toHaveCount(0)
}
screens.push(
  ...[
    { name: 'reuniao-voz', prepare: speaking },
    { name: 'tablet-reuniao-voz', size: tablet, prepare: speaking },
    { name: 'celular-reuniao-voz', size: phone, prepare: speaking },
    {
      name: 'celular-reuniao-voz-pauta',
      size: phone,
      prepare: async (page: Page) => {
        await speaking(page)
        await press(page, 'Ver a pauta')
        await expect(page.getByRole('region', { name: 'Pauta' })).toBeVisible()
      },
    },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=meet&voice=on&call=speaking#/reuniao/loja', setup: atMeetingDay })),
)

/** Takes the picture of what is on the page and finds what is wrong with it. */
async function looked(page: Page, name: string, problems: string[], expected?: RegExp): Promise<void> {
  await page.evaluate(() => document.fonts.ready)
  // The picture is of the screen, once the logo of the opening gave place to it.
  await expect(page.locator('#opening')).toHaveCount(0)
  await page.screenshot({ path: `shots/${name}.png` })

  await faultless(page, problems, expected)
}

/**
 * The background as this device keeps it until the server says otherwise, by the theme of the
 * picture, which waits for its scene and for the marks on the menu: both come after the screen.
 */
const behindTheMenu = (way: BackgroundWay, scene: Scene) => ({
  setup: async (page: Page) => {
    await atDrawingHour(page)
    await page.addInitScript((kept) => localStorage.setItem('background', kept), JSON.stringify({ way, scene, hour: false, daily: false, plain: false }))
  },
  prepare: async (page: Page) => {
    await expect(page.locator('[data-scene]').first()).toBeAttached()
    await pictured(page)
  },
})
/** The menu as the boards of its drawings show it: each way, each scene, folded and with no bot. */
screens.push(
  ...SCENES.map((scene) => ({ name: `menu-topo-${scene}`, path: '/?scene=day#/', ...behindTheMenu('top', scene) })),
  { name: 'menu-inteiro-sea', path: '/?scene=day#/', ...behindTheMenu('menu', 'sea') },
  { name: 'menu-inicio-mountains', path: '/?scene=day#/', ...behindTheMenu('home', 'mountains') },
  { name: 'celular-menu-conversas', path: '/?scene=day#/conversas', size: phone, ...behindTheMenu('top', 'garden') },
  { name: 'menu-recolhido', path: '/?scene=day#/', setup: (page: Page) => atDrawingHour(page).then(() => folded(page)) },
  { name: 'menu-sem-bot', path: '/?scene=nobody#/', ...behindTheMenu('top', 'garden') },
  {
    name: 'menu-escolher-fundo',
    path: '/?scene=day#/configuracoes/aparencia',
    setup: atDrawingHour,
    prepare: async (page: Page) => {
      await expect(await changeBackground(page)).toBeVisible()
    },
  },
)

/** The automation of the receipts, or the school one, with what is opened over it. */
const automationOpen = (name: string, ...presses: (string | RegExp)[]) => async (page: Page) => {
  await page.getByRole('main').getByRole('link', { name: new RegExp(name) }).click()
  for (const button of presses) await press(page, button)
}
screens.push(
  ...[
    { name: 'automacao-acontecimentos', prepare: automationOpen('Chega e-mail da escola', 'O que acontece: e-mail') },
    { name: 'automacao-juntar', prepare: automationOpen('Chega e-mail da escola', 'Mais sobre Quando', 'Agrupar vários em um') },
    { name: 'automacao-nao-acontecer', prepare: automationOpen('Chega e-mail da escola', 'Mais sobre Quando', 'Se não acontecer') },
    { name: 'automacao-passado', prepare: automationOpen('Chega e-mail da escola', 'Ver com o que já passou') },
    { name: 'automacao-vezes', prepare: automationOpen('Mando foto de um recibo', /Executada 3 vezes/) },
    {
      name: 'automacao-desfazer',
      prepare: async (page: Page) => {
        await automationOpen('Mando foto de um recibo', /Executada 3 vezes/)(page)
        await page.getByRole('button', { name: 'Desfazer' }).first().click()
      },
    },
  ].map((screen): Screen => ({ ...screen, path: '/?scene=day#/automacoes', setup: atDrawingHour })),
)

const shopChosen = async (page: Page) => page.getByRole('button', { name: /^Loja na internet/ }).click()
const panelShown = appears('heading', 'Faculdade')
const linkingSystem = async (page: Page) => {
  await press(page, 'Mais opções')
  await press(page, 'Conectar um sistema')
  await expect(page.getByRole('dialog', { name: 'Conectar um sistema' })).toBeVisible()
}
screens.push(
  ...everySize.flatMap(({ name, size }): Screen[] => [
    { name: `${name}equipes`, size, path: '/?scene=nobody#/equipe', prepare: shopChosen },
    { name: `${name}painelequipe`, size, path: '/?scene=teams#/equipe/faculdade', setup: atDrawingHour, prepare: panelShown },
  ]),
  { name: 'equipe-conversa', path: '/?scene=teams#/conversa/faculdade', setup: atDrawingHour },
  { name: 'equipe-convidado', path: '/?scene=guest', setup: atDrawingHour },
  { name: 'celular-equipe-convidado', size: phone, path: '/?scene=guest', setup: atDrawingHour },
  { name: 'equipe-ligar', path: '/?scene=teams#/conversa/faculdade', setup: atDrawingHour, prepare: linkingSystem },
)

/** The card "Você" and its window, with a name, a photo and the colour, on a wide screen and a phone. */
const youSaid = async (page: Page) => {
  await page.getByRole('region', { name: 'Você' }).getByRole('button', { name: 'Informar' }).click()
  const window = page.getByRole('dialog', { name: 'Você' })
  await window.getByRole('textbox', { name: 'Seu nome' }).fill('Marina')
  await window.getByRole('textbox', { name: 'Como os bots chamam você' }).fill('Má')
}
const youEmptyWindow = async (page: Page) => {
  await youSaid(page)
  await page.getByRole('radio', { name: 'Violeta' }).check()
}
const youAdjusting = async (page: Page) => {
  await youSaid(page)
  await givePhoto(page, 'someone')
  await expect(page.getByRole('dialog', { name: 'Ajustar foto' })).toBeVisible()
}
const youWithPhoto = async (page: Page) => {
  await youAdjusting(page)
  await page.getByRole('button', { name: 'Usar foto' }).click()
  await expect(page.getByRole('dialog', { name: 'Você' }).getByRole('button', { name: 'Trocar foto' })).toBeVisible()
}
const youSaved = async (page: Page) => {
  await youWithPhoto(page)
  await page.getByRole('button', { name: 'Salvar' }).click()
  await expect(page.getByRole('region', { name: 'Você' }).locator('img')).toBeVisible()
}
screens.push(
  ...[
    { name: '', size: undefined },
    { name: 'celular-', size: phone },
  ].flatMap(({ name, size }): Screen[] =>
    Object.entries({ cor: youEmptyWindow, ajustar: youAdjusting, foto: youWithPhoto, cartao: youSaved }).map(([state, prepare]) => ({
      name: `${name}voce-${state}`,
      size,
      path: '/?scene=still#/configuracoes/perfil',
      prepare,
    })),
  ),
)

for (const theme of ['light', 'dark'] as const) {
  for (const screen of screens) {
    test(`${screen.name}, ${theme}`, async ({ page }) => {
      const problems = problemsOf(page)

      await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
      if (screen.size) await page.setViewportSize(screen.size)
      await screen.setup?.(page)
      await page.goto(screen.path)
      await expect(page.getByRole('main')).toBeVisible()
      await screen.prepare?.(page)
      await looked(page, `${screen.name}-${theme}`, problems, screen.expected)
    })
  }
}

/** The moments of an answer on its way, as the drawings of it show them. */
const MOMENTS = ['pensando', 'fazendo', 'escrevendo', 'pronto', 'lista'] as const

/** Before the hour of the drawings, so that what is said of time reads the same at each run. */
const BEFORE_THE_HOUR = Date.parse('2026-12-22T09:40:57-03:00')

/** The workspace where Nina is at work in the conversation of the cart. */
const atWorkNow = (step?: Doing): Workspace => ({
  ...workspace,
  live: [{ conversationId: 'c1', activity: { agentId: 'nina', state: 'working', since: BEFORE_THE_HOUR, step } }],
})

async function moment(page: Page, server: Server, which: (typeof MOMENTS)[number]): Promise<void> {
  const since = BEFORE_THE_HOUR
  const tell = (event: Parameters<Server['tell']>[0]) => server.tell(event)
  const words = (text: string) => tell({ type: 'text', conversationId: 'c1', messageId: 'r1', text })
  const step = (status: 'running' | 'done') =>
    tell({ type: 'step', conversationId: 'c1', messageId: 'r1', step: { id: 's', kind: 'read', target: 'os gastos', status } })

  await say(page, '@Nina quanto gastei no mercado?')
  const { message } = await server.reply('send')
  tell({ type: 'message', conversationId: 'c1', message: { ...message, at: since } })
  tell({ type: 'message', conversationId: 'c1', message: { id: 'r1', agentId: 'nina', at: since, text: '', open: true } })
  server.activities({ agentId: 'nina', state: 'working', since })
  server.send({ type: 'workspace', workspace: atWorkNow() })
  await expect(page.locator('.visor')).toBeVisible()
  if (which === 'pensando') return
  if (which === 'fazendo') {
    step('running')
    const doing: Doing = { kind: 'read', target: 'os gastos' }
    server.activities({ agentId: 'nina', state: 'working', since, step: doing })
    server.send({ type: 'workspace', workspace: atWorkNow(doing) })
    await expect(page.locator('article').last().getByText('Lendo os gastos')).toHaveCount(2)
    return
  }
  step('running')
  step('done')
  words('Você gastou R$ 1.204,00 no mercado neste mês. É um pouco menos que no mês passado.')
  await expect(page.getByText('mês passado.')).toBeVisible()
  if (which === 'escrevendo') return
  tell({ type: 'closed', conversationId: 'c1', messageId: 'r1' })
  server.activities({ agentId: 'nina', state: 'done', tookMs: 8000 })
  server.send({ type: 'workspace', workspace })
  await expect(page.locator('article').last().locator('.bot.done')).toBeVisible()
}

for (const theme of ['light', 'dark'] as const) {
  for (const size of [undefined, phone]) {
    for (const which of MOMENTS) {
      const name = `${size ? 'celular-' : ''}espera-${which}-${theme}`
      test(name, async ({ page }) => {
        const problems = problemsOf(page)
        await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
        if (size) await page.setViewportSize(size)
        await atDrawingHour(page)
        const server = await Server.on(page)
        const list = which === 'lista'
        await page.goto(list ? '/#/conversas' : '/#/conversa/c1')
        await server.welcome(list ? atWorkNow() : workspace)
        // A phone shows the list alone; with room, the conversation is open beside it.
        if (!list || !size) await showCart(server, page, BEFORE_THE_HOUR)
        if (list) await expect(page.locator('.dots').first()).toBeVisible()
        else await moment(page, server, which)
        await looked(page, name, problems)
      })
    }
  }
}

// The long conversation, to be compared with its drawings.
for (const theme of ['light', 'dark'] as const) {
  for (const size of [undefined, phone]) {
    for (const list of [false, true]) {
      const name = `${size ? 'celular-' : ''}longa${list ? '-pular' : ''}`
      test(`${name}, ${theme}`, async ({ page }) => {
        const problems = problemsOf(page)
        await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
        if (size) await page.setViewportSize(size)
        const server = await Server.on(page)
        await page.goto('/#/conversa/c1')
        await server.welcome()
        await showTrip(server, page, trip())
        await expect(page.getByRole('button', { name: 'Ver tudo' })).toBeVisible()
        if (list) await jumpList(server, page)
        else server.tell({ type: 'offer', conversationId: 'c1', messageId: 'q2', state: 'open' })
        await looked(page, `${name}-${theme}`, problems)
      })
    }
  }
}

// The panel of the extension beside "No seu Chrome" of the drawing, at the width of the drawing
// and as wide as a tablet and a phone.
for (const theme of ['light', 'dark'] as const) {
  for (const [prefix, size] of [['', { width: 420, height: 480 }], ['tablet-', tablet], ['celular-', phone]] as const) {
    for (const linked of [true, false]) {
      const name = `${prefix}extensao${linked ? '' : '-ligar'}`
      test(`${name}, ${theme}`, async ({ page }) => {
        const problems = problemsOf(page)
        await page.emulateMedia({ colorScheme: theme, reducedMotion: 'reduce' })
        await page.setViewportSize(size)
        await imitatedPanel(page, { linked })
        if (linked) await givenAsDrawn(page)
        else await expect(page.getByRole('button', { name: 'Entrar com a minha conta' })).toBeVisible()
        await looked(page, `${name}-${theme}`, problems)
      })
    }
  }
}
