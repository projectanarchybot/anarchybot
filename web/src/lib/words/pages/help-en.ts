import type { HelpWords } from './help-pt'

const en: HelpWords = {
  bot: {
    name: 'How do I create a bot?',
    text: 'Tap create bot, give it a name and say what it will take care of. Then just ask.',
    go: 'Create a bot',
  },
  ask: {
    name: 'How do I ask for something?',
    text: 'Open the conversation with a bot and write as you would to a person. Whatever needs your permission, it asks first.',
    go: 'Open the conversation',
  },
  photo: {
    name: 'How do I send a photo or a file?',
    text: 'In the conversation, tap the attach button, choose the file and say what to do with it. A receipt, for instance, becomes a noted expense.',
    go: 'Open the conversation',
  },
  routine: {
    name: 'How do I make something repeat?',
    text: 'Create a routine: say what to do and when. It runs on its own and tells you when it is done.',
    go: 'See the routines',
  },
  call: {
    name: 'How do I talk instead of typing?',
    text: 'Turn the voice on in the settings. Then, in a conversation, tap the phone to call, or the microphone to send a voice message.',
    go: 'See the voice',
  },
  notices: {
    name: 'How do I get notices on my phone?',
    text: 'Under notices, turn them on for this device or tie a Telegram chat. You choose what arrives.',
    go: 'See the notices',
  },
  app: {
    name: 'How do I use it on my phone?',
    text: 'Open anarchy in the browser of the phone, sign in with your account and install it from the notice or from the menu of the browser. It works like an app.',
    go: 'Install',
  },
  spend: {
    name: 'How do I keep spending in check?',
    text: 'Set a limit for the month and for the day. When it is reached, the bots stop and tell you.',
    go: 'See the limit',
  },
  look: {
    name: 'How do I change the theme, the language or the size of the letters?',
    text: 'In the settings, choose the theme, the language and the size of the letters. It holds for this device.',
    go: 'Open the settings',
  },
  passwords: {
    name: 'How does a bot sign in to a site with my password?',
    text: 'Keep the password in the settings. A bot only uses it to fill in its own site and never shows it anywhere.',
    go: 'See the passwords',
  },
  people: {
    name: 'How do I invite someone?',
    text: 'Under people, invite with a link and choose what they can do. What is yours stays yours.',
    go: 'See the people',
  },
  backup: {
    name: 'How do I keep a copy of what I have?',
    text: 'Under backup, make a copy now or keep one a day. You can also go back in time.',
    go: 'See the copies',
  },
}

export default en
