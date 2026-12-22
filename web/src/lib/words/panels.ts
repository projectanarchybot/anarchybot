/**
 * The words of the terminal and of the preview, and of the switch of the terminal. They come with those
 * parts of the screen rather than with the first one, which has a ceiling: so both languages are here.
 */
import { t } from '../texts'

const pt = {
  terminal: {
    yours: 'Seu terminal',
    another: (n: number) => `Terminal ${n}`,
    add: 'Novo terminal',
    end: (name: string) => `Encerrar ${name}`,
    close: 'Fechar o terminal',
    input: 'Comando do terminal',
    tooMuch: 'Muita saída para ler de uma vez',
    leave: 'Ctrl+Shift+X sai do terminal',
    off: 'O terminal está desligado neste endereço.',
    turnOn: 'Ligar nas configurações',
    setting: 'Terminal no navegador',
    settingNote: 'Um shell no computador do anarchy, para quem entrou.',
    askCode: 'Quem usa o terminal pode fazer qualquer coisa no computador do anarchy. Digite o código que aparece na janela do programa.',
    code: 'Código de 6 números',
    confirm: 'Ligar o terminal',
  },
  preview: {
    frame: 'App em desenvolvimento',
    address: 'Endereço do app',
    placeholder: 'localhost:5173',
    reload: 'Recarregar',
    phone: 'Tamanho de celular',
    apart: 'Abrir à parte',
    close: 'Fechar a prévia',
    off: 'A prévia está desligada neste endereço. Num endereço público ela precisa de um endereço próprio: abra o programa com --preview-address.',
    pick: 'Escolha a porta do app',
    none: 'Nenhum app desta pasta está ouvindo agora. Se ele está em outra porta, digite no campo acima.',
    wrong: 'Digite uma porta deste computador, como 5173 ou localhost:5173/pagar.',
  },
}

const en: typeof pt = {
  terminal: {
    yours: 'Your terminal',
    another: (n) => `Terminal ${n}`,
    add: 'New terminal',
    end: (name) => `End ${name}`,
    close: 'Close the terminal',
    input: 'Terminal command',
    tooMuch: 'Too much output to read at once',
    leave: 'Ctrl+Shift+X leaves the terminal',
    off: 'The terminal is off at this address.',
    turnOn: 'Turn it on in the settings',
    setting: 'Terminal in the browser',
    settingNote: 'A shell on the computer of anarchy, for who entered.',
    askCode: 'Whoever uses the terminal can do anything on the computer of anarchy. Type the code shown in the window of the program.',
    code: '6-digit code',
    confirm: 'Turn the terminal on',
  },
  preview: {
    frame: 'App being made',
    address: 'Address of the app',
    placeholder: 'localhost:5173',
    reload: 'Reload',
    phone: 'Phone size',
    apart: 'Open apart',
    close: 'Close the preview',
    off: 'The preview is off at this address. On a public address it needs one of its own: start the program with --preview-address.',
    pick: 'Choose the port of the app',
    none: 'No app of this folder is listening now. If it is on another port, type it in the field above.',
    wrong: 'Type a port of this computer, like 5173 or localhost:5173/pay.',
  },
}

export const words = t.language === 'pt-BR' ? pt : en
