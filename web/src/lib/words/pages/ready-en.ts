import type { ReadyWords } from '../../../ready/words'

const words: ReadyWords = {
  note: 'Made by us. Everything arrives off and you change what you want.',
  search: 'Search',
  subjectsLabel: 'Subject',
  subjects: { all: 'All', home: 'Home', money: 'Money', study: 'Study', work: 'Work', health: 'Health' },
  bots: 'Bots',
  tasks: 'Routines and flows',
  put: 'Add',
  putNamed: (name) => `Add ${name}`,
  owned: 'You have it',
  none: 'Nothing by that name.',
  may: {
    calendarAndMail: 'Reads calendar and e-mail',
    mail: 'Reads the e-mail',
    calendar: 'Reads the calendar',
    files: 'Reads your files',
    web: 'Searches the internet',
    waits: 'Waits for your yes',
    neverPays: 'Never pays',
    listsOnly: 'Only writes in your lists',
    asTheBot: 'Does only what the bot already may',
  },
  who: 'Who does it',
  whoStep: (step) => `Who does it: ${step}`,
  choose: 'Choose a bot',
  you: 'You',
  noBots: 'Add a bot first. One of yours does this.',
  canDo: (name, may) => `What ${name} may do: ${may}.`,
  nothingNew: 'Nothing new is permitted: whoever does it uses only what it already may.',
  needs: (app) => `Needs the ${app} app, which is not linked yet.`,
  oneAutomation: '1 automation',
  arrivesOff: 'Arrives off',
  cards: {
    home: { title: 'Home and shopping', detail: 'Lists, groceries and what is running out' },
    money: { title: 'Bills of the month', detail: 'Remembers what is due and compares' },
    study: { title: 'Study', detail: 'Splits the subject and asks questions' },
    trip: { title: 'Trips', detail: 'Searches, compares and draws the route' },
  },
  morningBrief: {
    title: 'Good morning',
    detail: 'Calendar, bills and messages, at 7:00',
    task: 'Say good morning and gather what there is today: appointments, bills that are due and messages that ask for an answer. Short, as a list.',
  },
  billArrives: {
    title: 'A bill arrives',
    detail: 'Reads, notes it and warns before it is due',
    task: 'If the e-mail is a bill, note the amount, the due day and who charges in the bills, with a warning before it is due. If it is not, do nothing.',
  },
  college: {
    title: 'College paper',
    detail: 'Research, write, review',
    steps: [
      ['Research', 'Research the asked subject and say where each thing came from.'],
      ['Write', 'Write the paper with what was found.'],
      ['Review', 'Review the text and point out what is missing.'],
    ],
  },
  customers: {
    title: 'Answer customers',
    detail: 'One writes, another checks, you send',
    steps: [
      ['Write', 'Write the answer to the customer.'],
      ['Check', 'Check the answer: the tone, the prices and what was promised.'],
      ['Send', 'Send the answer.'],
    ],
  },
  medicine: {
    title: 'Time for medicine',
    detail: 'Every day, at 8:00',
    task: 'Say which medicines are set for today and at what time. If there is none, say nothing.',
  },
}

export default words
