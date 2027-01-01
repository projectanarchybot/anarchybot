/**
 * No screen asks for a command. Caught here: a text of any language, of the web, the extension or the
 * apps, that holds a shell command or a flag, or tells to open a terminal, edit a file or look at the
 * window of the program; and a new box of "copy this command" on a screen. What the server says is
 * looked at by `no_command.rs` of the engine lab.
 */
import { readdirSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const ROOT = fileURLToPath(new URL('../../', import.meta.url))
const LOOKED_AT = ['web/src', 'extension', 'native', 'android/app/src/main', 'android/shared/src/main', 'android/watch/src/main', 'ios/App', 'ios/Shared']

const ASKS: [what: string, found: RegExp][] = [
  ['a shell command', /\b(npm|npx|curl|wget|sudo|apt|apt-get|winget|brew)\s+[a-z-]{2,}|\bdocker\s+(run|pull|compose|exec)\b|\bpass-cli\b|\b(claude|codex|opencode|goose|kimi)\s+(auth|login|configure)\s*$/],
  ['a command of the program', /\banarchy-bot\s+(code|update|restore|serve|share|install|uninstall|remove|backup|account|reset|invite|start|stop|status|open|domain)\b/],
  ['a flag', /(^|[\s“"])--[a-z][a-z-]+(?![a-z-]*[:=(])/],
  ['a command to run', /\b(rode|run|ejecuta|use|usa) (este |this |the |o |el )?(comando|command)\b|\b(com o|with the|con el) (comando|command)\b/i],
  ['a terminal to open', /\b(num|no|in a|en una|en un|abra o|open a|abre una) terminal\b/i],
  ['a file to edit', /\b(edite|edit|edita) (o |the |el )?(arquivo|file|archivo)\b/i],
  ['the window of the program', /janela do programa|window of the program|program.s window|program window|ventana del programa/i],
  ['a program to install by hand', /\b(programa|program) (op|bw)\b|\b(op|bw) program\b/],
]

/** What stays, and why. One marked with a package is taken out by it. */
const STAYS: [file: string, holds: string, why: string][] = [
  ['shop/registration.ts', 'pass-cli', 'being taken out: the program does it'],
  ['words/pages/registrations-', 'pass-cli', 'the same'],
  ['words/pages/registrations-', ' op', 'the same'],
  ['words/pages/registrations-', ' bw ', 'the same'],
  ['words/pages/', 'anarchy-bot update', 'package 195: the card of the program'],
  ['words/pages/', '--certificate', 'package 195: an address of one’s own'],
  ['words/pages/', '--opção', 'the command of a tool of the person, which is what they choose (complete mode)'],
  ['words/pages/', '--option', 'the same, in English'],
  ['words/pages/', '--opcion', 'the same, in Spanish'],
  // The sign-in line the server still names for an account, never shown: its presence is what is read.
  ['lib/demo/', 'claude auth login', 'made-up answer of the server, not a text of a screen'],
  ['lib/demo/', 'codex login', 'the same'],
]

/** Boxes with a button to copy: none of them holds a command for a terminal. */
const COPIES: Record<string, string> = {
  'web/src/routines/CallSecret.svelte': 'the address and secret an outside service calls with (advanced)',
  'web/src/people/PeoplePage.svelte': 'a link of invitation to send',
  'web/src/people/SeveralInvite.svelte': 'a link of invitation to send',
  'web/src/conversation/GuestDialog.svelte': 'a link for a guest',
  'web/src/care/KeyShown.svelte': 'a key and an address for another app',
  'web/src/settings/CopyPlaceDialog.svelte': 'the key that locks the copies, to keep',
  'web/src/settings/SignInDialog.svelte': 'the return address for the form of another service',
  'web/src/settings/WhatsappDialog.svelte': 'what the form of Meta asks for',
  'web/src/shop/RegistrationFields.svelte': 'what the form of a service asks for',
  'web/src/settings/ConnectorDialog.svelte': 'the program the person chose to connect (complete mode)',
}

function filesIn(folder: string): string[] {
  return readdirSync(ROOT + folder, { withFileTypes: true }).flatMap((entry) => {
    const path = `${folder}/${entry.name}`
    if (entry.isDirectory()) return ['node_modules', 'dist', 'build', 'tests'].includes(entry.name) ? [] : filesIn(path)
    return /\.(ts|svelte|json|js|mjs|kt|swift|xml)$/.test(entry.name) && !/\.test\./.test(entry.name) ? [path] : []
  })
}

const QUOTED = /(["'`])((?:\\.|(?!\1).)*)\1/g

/** The texts of one line: what is quoted, or what stands between two tags of an XML. Comments are not texts. */
function textsOf(line: string, xml: boolean): string[] {
  if (/^\s*(\/\/|\/\*|\*|<!--)/.test(line)) return []
  const found = xml ? [...line.matchAll(/>([^<]+)</g)].map((one) => one[1]!) : [...line.matchAll(QUOTED)].map((one) => one[2]!)
  // A word alone is an argument or a name, never a sentence.
  return found.filter((text) => text.includes(' '))
}

const files = LOOKED_AT.flatMap(filesIn)

describe('no screen asks for a command', () => {
  it('in any text of the web or of the apps', () => {
    const asked = files.flatMap((file) =>
      readFileSync(ROOT + file, 'utf8')
        .split('\n')
        .flatMap((line, at) =>
          textsOf(line, file.endsWith('.xml')).flatMap((text) => {
            const rule = ASKS.find(([, found]) => found.test(text))
            const stays = STAYS.some(([part, holds]) => file.includes(part) && text.includes(holds))
            return rule && !stays ? [`${file}:${at + 1} holds ${rule[0]}: ${text}`] : []
          }),
        ),
    )
    expect(asked).toEqual([])
  })

  it('and no new box to copy from', () => {
    const used = files.filter((file) => file.endsWith('.svelte') && /<Command[\s/>]/.test(readFileSync(ROOT + file, 'utf8')))
    expect(used.filter((file) => !(file in COPIES))).toEqual([])
  })
})
