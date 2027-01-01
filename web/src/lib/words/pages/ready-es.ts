import type { ReadyWords } from '../../../ready/words'

const words: ReadyWords = {
  subjectsLabel: 'Tema',
  subjects: { all: 'Todo', home: 'Casa', money: 'Dinero', study: 'Estudio', work: 'Trabajo', health: 'Salud' },
  bots: 'Bots',
  tasks: 'Rutinas y flujos',
  put: 'Agregar',
  putNamed: (name) => `Agregar ${name}`,
  owned: 'Ya lo tienes',
  none: 'Nada con ese nombre.',
  may: {
    calendarAndMail: 'Lee la agenda y el correo',
    mail: 'Lee el correo',
    calendar: 'Lee la agenda',
    files: 'Lee tus archivos',
    web: 'Busca en internet',
    waits: 'Espera tu aprobación',
    neverPays: 'Nunca paga',
    listsOnly: 'Solo escribe en tus listas',
    asTheBot: 'Hace solo lo que el bot ya puede',
  },
  who: 'Quién lo hace',
  whoStep: (step) => `Quién lo hace: ${step}`,
  choose: 'Elige un bot',
  you: 'Tú',
  noBots: 'Primero agrega un bot. Uno de los tuyos hace esto.',
  canDo: (name, may) => `Lo que ${name} puede hacer: ${may}.`,
  nothingNew: 'No se permite nada nuevo: quien lo hace usa solo lo que ya puede.',
  needs: (app) => `Necesita la app ${app}, que todavía no está conectada.`,
  oneAutomation: '1 automatización',
  arrivesOff: 'Llega desactivada',
  cards: {
    home: { title: 'Casa y compras', detail: 'Listas, súper y lo que se está acabando' },
    money: { title: 'Cuentas del mes', detail: 'Recuerda lo que vence y compara' },
    study: { title: 'Estudio', detail: 'Divide la materia y hace preguntas' },
    trip: { title: 'Viajes', detail: 'Busca, compara y arma el recorrido' },
  },
  morningBrief: {
    title: 'Buenos días',
    detail: 'Agenda, cuentas y mensajes, a las 7:00',
    task: 'Da los buenos días y junta lo que hay hoy: citas, cuentas que vencen y mensajes que piden respuesta. Corto, en lista.',
  },
  billArrives: {
    title: 'Llega una cuenta',
    detail: 'La lee, la anota y avisa antes de que venza',
    task: 'Si el correo es una cuenta, registra el importe, el día de vencimiento y quién cobra en las cuentas, con un aviso antes de que venza. Si no lo es, no hagas nada.',
  },
  college: {
    title: 'Trabajo de la universidad',
    detail: 'Investigar, escribir, revisar',
    steps: [
      ['Investigar', 'Investiga el tema pedido y di de dónde salió cada cosa.'],
      ['Escribir', 'Escribe el trabajo con lo que se encontró.'],
      ['Revisar', 'Revisa el texto y señala lo que falta.'],
    ],
  },
  customers: {
    title: 'Responder clientes',
    detail: 'Uno escribe, otro revisa, tú envías',
    steps: [
      ['Escribir', 'Escribe la respuesta al cliente.'],
      ['Revisar', 'Revisa la respuesta: el tono, los precios y lo que se prometió.'],
      ['Enviar', 'Envía la respuesta.'],
    ],
  },
  medicine: {
    title: 'Hora de la medicina',
    detail: 'Cada día, a las 8:00',
    task: 'Di qué medicinas están marcadas para hoy y a qué hora. Si no hay ninguna, no digas nada.',
  },
}

export default words
