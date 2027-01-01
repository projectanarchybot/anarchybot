/** The twelve short answers of "Ajuda". They open only with it. */
const pt = {
  bot: {
    name: 'Como crio um bot?',
    text: 'Toque em criar bot, dê um nome e descreva do que ele vai cuidar. Depois, é só pedir.',
    go: 'Criar um bot',
  },
  ask: {
    name: 'Como faço um pedido?',
    text: 'Abra a conversa com um bot e escreva como para uma pessoa. O que precisar da sua permissão, ele pergunta antes.',
    go: 'Abrir a conversa',
  },
  photo: {
    name: 'Como mando uma foto ou um arquivo?',
    text: 'Na conversa, toque no botão de anexar, escolha o arquivo e informe o que fazer com ele. Um recibo, por exemplo, vira gasto registrado.',
    go: 'Abrir a conversa',
  },
  routine: {
    name: 'Como faço algo se repetir?',
    text: 'Crie uma rotina: informe o que fazer e quando. Ela é executada sozinha e avisa você quando termina.',
    go: 'Ver as rotinas',
  },
  call: {
    name: 'Como falo em vez de escrever?',
    text: 'Ative a voz nas configurações. Depois, na conversa, toque no telefone para ligar, ou no microfone para enviar um áudio.',
    go: 'Ver a voz',
  },
  notices: {
    name: 'Como recebo avisos no celular?',
    text: 'Em avisos, ative os avisos neste aparelho ou conecte uma conversa do Telegram. Você escolhe o que chega.',
    go: 'Ver os avisos',
  },
  app: {
    name: 'Como uso no celular?',
    text: 'Abra o anarchy no navegador do celular, entre com a sua conta e instale pelo aviso ou pelo menu do navegador. Fica como um aplicativo.',
    go: 'Instalar',
  },
  spend: {
    name: 'Como controlo o gasto?',
    text: 'Defina um limite por mês e por dia. Ao atingi-lo, os bots param e avisam você.',
    go: 'Ver o limite',
  },
  look: {
    name: 'Como mudo o tema, o idioma ou o tamanho das letras?',
    text: 'Nas configurações, escolha o tema, o idioma e o tamanho das letras. Vale para este aparelho.',
    go: 'Abrir as configurações',
  },
  passwords: {
    name: 'Como o bot entra num site com a minha senha?',
    text: 'Salve a senha nas configurações. O bot só a usa para preencher o site correspondente e não a exibe em nenhum lugar.',
    go: 'Ver as senhas',
  },
  people: {
    name: 'Como convido outra pessoa?',
    text: 'Em pessoas, convide por um link e escolha o que ela pode fazer. O que é seu continua seu.',
    go: 'Ver as pessoas',
  },
  backup: {
    name: 'Como faço um backup do que tenho?',
    text: 'Em backup, faça um agora ou deixe um por dia. Também é possível restaurar no tempo.',
    go: 'Ver os backups',
  },
}

export type HelpWords = typeof pt
export default pt
