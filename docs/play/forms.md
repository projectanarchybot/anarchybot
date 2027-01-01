# The forms of the Play Console, answered

Answers for the app as it is in this repository, each with where the code shows it. Checked against Google's pages on 2026-12-25 (links at the end). Whoever sends the app confirms them: the developer answers for them.

## App access

The app opens nothing without an account and a server on it. Give the reviewer the test account made for them ([reviewer.md](reviewer.md)). Entrance: `android/app/src/main/kotlin/anarchy/app/screens/AccountEntrance.kt`.

## Ads

No ads. No advertising or analytics library: `android/gradle/libs.versions.toml`, `android/app/build.gradle.kts`.

## Content rating (IARC)

| Question | Answer | Where |
|---|---|---|
| Category | Utility, productivity, communication or other (not a game) | |
| Violence, sex, language, drugs, gambling | Nothing of the app's own | |
| Users can talk to each other or exchange content | Yes: people of the same server share conversations | `crates/server/src/people.rs` |
| Content made by AI | Yes: the bots answer through Claude Code or Codex | `crates/engine/src` |
| Shares the location with others | Only with the person's own server, when they approve a bot's request | `android/app/src/main/kotlin/anarchy/app/screens/Whereabouts.kt` |
| Sells digital goods | No | |

## Target audience

18 and over. Not designed for children (the AI accounts a server links are for adults under their terms).

## AI-generated content

In-app reporting: the menu of an answer (hold the name of the bot) has **Report answer**, with a reason and a note (`android/app/src/main/kotlin/anarchy/app/screens/Message.kt`, `android/app/src/main/kotlin/anarchy/app/screens/Report.kt`, `crates/core/src/answer_reports.rs`). It reaches whoever takes care of that server, who sees it in Settings, and, once the project has its address, also the developer: the reason and the note, and the answer only with the switch on (`crates/server/src/reports_out.rs`, [reports](../denuncias.md)). **Read before answering:** until that address is set, a report does not reach the developer by itself; answer the policy's "to developers" only with a build that has it.

## Data safety

"Collected" means leaving the device. It goes to the server the person chose, which the developer does not run; to be on the safe side it is declared as collected, not shared, for app functionality only.

| Type | Collected | Optional | Where |
|---|---|---|---|
| Name | Yes, when invited | No | `crates/server/src/entry.rs` |
| Email address, emails and calendar events (when the person links an e-mail or calendar) | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/screens/MailPage.kt`, `android/app/src/main/kotlin/anarchy/app/screens/MailLetter.kt`, `android/app/src/main/kotlin/anarchy/app/screens/CalendarLink.kt` |
| Other info (the password of what is linked, kept on the server) | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/screens/MailPage.kt`, `android/app/src/main/kotlin/anarchy/app/screens/CalendarLink.kt` |
| Other user-generated content (a report to the developer: reason, note and, if chosen, the bot's answer; only once the address is set) | Yes | Yes | `crates/server/src/reports_out.rs` |
| Messages (other in-app messages) | Yes | No | `android/shared/src/main/kotlin/anarchy/shared/contract/Commands.kt` |
| Photos, files and documents | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/screens/Attach.kt` |
| Voice or sound recordings | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/call/LiveCall.kt`, `android/app/src/main/kotlin/anarchy/app/screens/Composer.kt` |
| Videos (camera during a call) | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/screens/CallCamera.kt` |
| Approximate and precise location | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/screens/Whereabouts.kt` (1, 2 or 3 decimal places) |
| Health, financial information the person writes | Yes | Yes | `android/shared/src/main/kotlin/anarchy/shared/things` |
| Device or other IDs (notification address) | Yes | Yes | `android/app/src/main/kotlin/anarchy/app/notify/Push.kt` |

- **Encrypted in transit:** answer **No**. It is HTTPS over the internet, but a server on the home network may be reached by plain HTTP (`android/shared/src/main/kotlin/anarchy/shared/link/Address.kt`, `android/shared/src/main/res/xml/network.xml`).
- **Can people ask for deletion:** yes. In the app, Settings → Erase account; on the web, the [privacy policy](privacy.md), "How long it is kept, and deleting your account".
- **Account creation:** an account is made by accepting an invitation of whoever takes care of a server.
- **Privacy policy:** the address of [privacy.md](privacy.md) on the `main` branch. The app links to it in Settings.

## Permissions that are asked about

| Permission | Why | Where |
|---|---|---|
| Camera | Photos the person takes to send, and the camera of a call | `android/app/src/main/kotlin/anarchy/app/screens/Attach.kt`, `android/app/src/main/kotlin/anarchy/app/screens/CallCamera.kt` |
| Microphone | Voice messages and calls with bots | `android/app/src/main/kotlin/anarchy/app/call/LiveCall.kt` |
| Location, fine and coarse | Only when a bot asks and the person approves; foreground only | `android/app/src/main/kotlin/anarchy/app/screens/Whereabouts.kt` |
| Exact alarm (`SCHEDULE_EXACT_ALARM`) | Alarms the person asks a bot for; the person allows it in the system | `android/app/src/main/kotlin/anarchy/app/alarms/Ringing.kt` |
| Full-screen intent | A bot calling the person. Declare that calls are **not** the core function: the system then asks the person | `android/app/src/main/kotlin/anarchy/app/notify/Notices.kt` |
| Biometrics | Optional lock of the app | `android/app/src/main/kotlin/anarchy/app/screens/Lock.kt` |

No permission to install packages in the store's build: `android/ci/bundle check` refuses it.

## Foreground services

Each type needs a short video of the person starting it (to be recorded by whoever sends the app).

| Type | What it does | Started by | Where |
|---|---|---|---|
| `microphone` + `phoneCall` | A call with a bot | The person taps call, or answers one | `android/app/src/main/kotlin/anarchy/app/call/PhoneStanding.kt` |
| `microphone` (watch) | Recording what is said to a bot | The person taps talk | `android/watch/src/main/kotlin/anarchy/watch/record/Listening.kt` |
| `mediaPlayback` | Listening to answers, in the car too | The person plays one | `android/app/src/main/kotlin/anarchy/app/car/Library.kt` |
| `specialUse` | Keeps the link to the person's own server when the phone has no notification service | A switch in Settings, off by default | `android/app/src/main/kotlin/anarchy/app/notify/Alive.kt` |

If deferred or interrupted: the call or recording is cut; with `specialUse`, notices arrive only when the app is opened.

## Other declarations

- **Health:** the app keeps medicine reminders and health notes the person writes. No medical advice as a function, no health data from sensors.
- **Financial features:** none. Expenses are notes; no payment, loan or investment service.
- **News, government:** no.

## Pages read on 2026-12-25

- [Target API level](https://support.google.com/googleplay/android-developer/answer/11926878): from 2026-08-31 new apps target API 36 (Wear OS: 35). The app targets 36.
- [AI-generated content](https://support.google.com/googleplay/android-developer/answer/13985936)
- [User data](https://support.google.com/googleplay/android-developer/answer/10144311) and [account deletion](https://support.google.com/googleplay/android-developer/answer/13327111)
- [Data safety](https://support.google.com/googleplay/android-developer/answer/10787469)
- [Foreground services and full-screen intent](https://support.google.com/googleplay/android-developer/answer/13392821)
- [Testing for new personal accounts](https://support.google.com/googleplay/android-developer/answer/14151465): 12 testers opted in for 14 days in a row before production.
- [Sign-in details for review](https://support.google.com/googleplay/android-developer/answer/15748846)
- [Store listing assets](https://support.google.com/googleplay/android-developer/answer/9866151) and [metadata](https://support.google.com/googleplay/android-developer/answer/9898842)
- [Developer verification](https://developer.android.com/developer-verification): enforced in Brazil from 2026-09-30.
