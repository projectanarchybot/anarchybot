# How to publish a version

A version is published by the owner, in two halves: GitHub builds it and leaves a draft, and the
owner signs it on their own computer and makes it public. A server only takes what was signed with
the owner's keys, so whoever takes over the repository or the account cannot make a server run
anything.

## Once, before the first version: the keys

Two pairs: the main one, used to sign, and a spare kept somewhere else for the day the main one is
lost or stolen. You need OpenSSL 3 (on Windows, the one in Git Bash; on a Mac, `brew install openssl`).

```sh
release/sign.sh keys ~/anarchy-main.key
release/sign.sh keys ~/anarchy-spare.key
```

Each prints one line, the public key. Put both lines in `crates/server/release-keys.txt` and commit.
The files with the private keys never go to GitHub, to the repository or to a message. Keep a copy
of each off this computer. Until the two public lines are there, no program takes any update.

The list of the store has two more pairs of its own, so that losing one of these keys does not give
away what the other signs:

```sh
release/sign.sh keys ~/anarchy-list.key
release/sign.sh keys ~/anarchy-list-spare.key
```

Put their public lines in `crates/server/list-keys.txt` and commit. While that file has no key, no
program asks for a list: each goes on with the one it came with.

## Each version

1. **Number.** Change `version` in `Cargo.toml` (three numbers, the last two below 1000), run
   `cargo metadata --format-version 1 >/dev/null`, commit and push.
2. **Tag.** `git tag v1.4.2 && git push origin v1.4.2`. The Package workflow refuses a tag that is
   not that number or is not above the last one published.
3. **Wait** for the run of the tag to end. If it is green there is a draft release. Check that the
   run is of the commit you meant to publish.
4. **Download** what you sign:

   ```sh
   mkdir sign && cd sign
   gh release download v1.4.2 --pattern stable.json --pattern SHA256SUMS --pattern anarchy-bot.apk
   ```

   `anarchy-bot.apk` is the app of the phone that a server hands to the phones of who entered. It
   comes unsigned. Sign it in place with the key of the app, the one of the store (`apksigner` comes
   with the build tools of Android):

   ```sh
   apksigner sign --ks ~/anarchy-android.jks anarchy-bot.apk
   ```

   A phone only takes it over an app signed with the same key. Keep the key off this computer too.
   `sign.sh` writes into `stable.json` the size and the sum of the one that lies beside it.

5. **Say what changed** in `stable.json`, in `changes.pt` and `changes.en`: up to five entries each,
   like the one below. Leave `serial` as it is: signing writes it.

   ```json
   {"icon": "calendar", "title": "Warns of clashing times", "text": "The bot says so and offers another time."}
   ```

   `icon` is one of `bell`, `calendar`, `chat`, `clock`, `file`, `folder`, `globe`, `image`, `lock`,
   `mail`, `mic`, `phone`, `shield` or `users`. A title takes up to 80 characters and a text up to
   200, both plain text.
6. **Sign and check** (from the folder `sign`):

   ```sh
   ../release/sign.sh sign ~/anarchy-main.key stable.json SHA256SUMS
   ../release/sign.sh check stable.json
   ```

   If the list of the store has a key, sign it too: download `store-list.json` with the others, run
   `../release/sign.sh sign ~/anarchy-list.key store-list.json`, and upload it in step 7 with its
   `.sig`.

7. **Upload** and publish:

   ```sh
   gh release upload v1.4.2 anarchy-bot.apk stable.json stable.json.sig SHA256SUMS.sig --clobber
   gh release edit v1.4.2 --draft=false --latest
   ```

8. **Record what went out.** The run of the tag left an artifact named `published`. Put it over the
   folder `published/`, check the change and commit it:

   ```sh
   gh run download <number of the run> --name published --dir published
   git diff published && git add published && git commit -m "Record version 1.4.2" && git push
   ```

   The next tag is refused until this is done. From then on the tests fail if a step of the database
   that went out changes, and if the contract with the apps stops serving one that is out.

## A version to be tried first

Servers set to take test versions also read `test.json` of the newest release. To put a version
there, tag it and sign it like any other, with these differences: the file is named `test.json` and
says `"channel": "test"`, its release is published as a prerelease, and the file goes to the newest
release that is not one.

```sh
gh release download v1.6.0 --pattern stable.json --pattern SHA256SUMS --pattern anarchy-bot.apk
apksigner sign --ks ~/anarchy-android.jks anarchy-bot.apk
sed 's/"channel": "stable"/"channel": "test"/' stable.json >test.json
# say what changed in test.json
../release/sign.sh sign ~/anarchy-main.key test.json SHA256SUMS
gh release upload v1.6.0 anarchy-bot.apk test.json test.json.sig SHA256SUMS.sig --clobber
gh release edit v1.6.0 --draft=false --prerelease
gh release upload v1.5.0 test.json test.json.sig --clobber   # the newest that is not a prerelease
```

Record it as in step 8, so that the next one is numbered above it. While the test goes on, upload
`test.json` again to each new release. A server that takes test versions also takes the stable ones
that are above them; one that goes back to stable versions only keeps what it has until a stable one
passes it.

## Stopping a version, or giving it to part of the servers

Both are said in `stable.json` of the newest release (or in its `test.json`, for a version being
tried), which is signed again:

- `stopped`: versions no server is to take, like `["1.4.2"]`. A server that already runs one is not
  taken back.
- `share`: of the servers, how many in a hundred are to take it on their own, from 0 to 100. Each
  server draws its own number for each version and tells it to nobody. Whoever presses the button to
  look sees the version whatever the share is.

```sh
gh release download --pattern stable.json --pattern stable.json.sig   # the newest
# change stopped or share
../release/sign.sh sign ~/anarchy-main.key stable.json
gh release upload v1.4.2 stable.json stable.json.sig --clobber
```

A server refuses a file with a lower `serial` than one it has seen, so an old file cannot bring a
stopped version back.

## The list of the store

`store-list.json` of the newest release is the table of the services of the store. A program asks
for it once a day, and takes it only when it is signed by a key of `list-keys.txt`, was made for its
version or a newer one and has a higher `serial` than the one it has. Between releases, change it
and sign it again:

```sh
gh release download --pattern store-list.json   # the newest
# change it
../release/sign.sh sign ~/anarchy-list.key store-list.json
gh release upload v1.4.2 store-list.json store-list.json.sig --clobber
```

- Add the key of a service to `down` while it does not answer: the store says so and no new link is
  made. Take it out when it is back.
- Add it to `left` when it is gone for good: it leaves the store, and whoever linked it goes on using
  it, told that it is no longer checked.
- Change its words, name or pages, or add a new service that is entered in the browser or is open.
  The address of a linked account never changes by itself: the person is asked to enter again.

The workflow "Services" knocks at the addresses once a week and writes what it found in the summary
of its run. It changes nothing.

## The programs for Mac

GitHub gives this repository no Mac machines now, so they are not built and a release goes out
without them; the summary of the run says so, and a server on a Mac finds nothing newer. When there
are machines again, set the repository variable `MAC_PACKAGES` to `yes`.

## The number of the contract

`CONTRACT` in `web/src/lib/protocol.ts` and `SPEAKS` in `crates/server/src/contract.rs` say which
contract the screen and the server speak; `LEAST_CONTRACT` and `LEAST` say the oldest one still
taken. Adding to the contract is free. To remove or change something, move the least numbers past the
contract that has it, which is only accepted six months after it was last published.

## The app of the iPhone

The workflow "TestFlight" archives the app, signs it and sends it to App Store Connect. It only runs by
hand, never by a push nor in a fork. Until the four secrets below exist it stops at an archive without a
signature, so running it costs nothing and sends nothing. Everything here is done in a browser.

### Once

1. Enrol in the [Apple Developer Program](https://developer.apple.com/programs/enroll/) (paid, by the
   year) and accept the agreements that App Store Connect shows.
2. In the developer site, under **Certificates, Identifiers & Profiles → Identifiers**, register the app
   group `group.anarchy.app`, then the app identifiers `anarchy.app` and `anarchy.app.widgets`, both
   with **App Groups** on and that group chosen.
3. In [App Store Connect](https://appstoreconnect.apple.com), **Apps → + → New App**: iOS, the name of
   [the listing](appstore/listing.md), Portuguese (Brazil) as the first language, bundle
   `anarchy.app`, and any short code as SKU.
4. **Users and Access → Integrations → App Store Connect API**: ask for access, then **Team Keys →
   Generate**, with the role **Admin** (what lets Apple sign in the cloud). Note the **Issuer ID** and
   the **Key ID**, and download the file of the key, which is offered only once.
5. The **Team ID** is shown in the developer site under **Membership details**.
6. In GitHub, **Settings → Secrets and variables → Actions → New repository secret**, four times:
   `APP_STORE_KEY` (all that is written in the file of the key, from the first line to the last),
   `APP_STORE_KEY_ID`, `APP_STORE_ISSUER_ID` and `APPLE_TEAM_ID`.

The key is only read by the step that signs, written to a file that it removes, and never printed.

### Each version

1. **Actions → TestFlight → Run workflow**, on `main`. Check **Also make the pictures of the store** when
   the screens changed.
2. In App Store Connect, **TestFlight**: wait for the build to be accepted. Add yourself under
   **Internal Testing**. For people outside the account, make an external group; Apple reviews the
   first build of a version before they get it. A build lasts 90 days.
3. For the store, **Distribution → + version**, choose the build, fill the page from
   [the listing](appstore/listing.md) and the pictures from the `store-pictures` file of the run, and
   the questions of privacy from [the answers](appstore/privacy-answers.md).
4. Under **Phased Release for Automatic Updates** choose **Release update over a 7-day period** (1, 2, 5,
   10, 20, 50 and 100 in a hundred, by day). It can be paused for up to 30 days in all, or opened to
   everybody. Whoever presses "Atualizar" in the app gets it at once whatever the day. A first version
   has no phases.
5. **Add for Review**.

### What the review needs

- **An account to try it.** App Review only sees the app with an account that has a server on: make an
  account for them alone, keep that server on while the review lasts, turn the confirmation by e-mail
  off on it (the reviewer cannot read that e-mail), and write the e-mail and the password in **App
  Review Information**, never in this repository.
- **Notes for the reviewer**, in that same box: the app is the screen of an assistant that runs on the
  person's own computer; the answers of the bots are made by the AI account linked there; a long press on
  the name of a bot above an answer reports it.

### Risks of refusal known today

Read on Apple's pages on 2027-01-01 ([guidelines](https://developer.apple.com/app-store/review/guidelines/),
last updated on 2026-10-16). Nothing here is certain until Apple answers.

- **5.1.1(v), deleting the account.** The app opens the page of the site that makes an account, so it must
  also let the person delete it from the app. It deletes the membership of a server, not the account of
  the site yet.
- **5.1.2(i), AI of others.** Apple asks that the person be told, and agree, before what is personal goes
  to an AI of another company. The privacy policy says it; the app does not ask yet.
- **4.2.7(e), thin clients.** An app that only shows what runs elsewhere may be read as one.
- **3.1.1, payments.** "Criar conta" opens the site, where there are paid plans. If the review objects,
  that button has to go on the iPhone.

### Confirmed on Apple's pages on 2027-01-01

- Uploads are built with Xcode 26 and the iOS 26 SDK or later
  ([upcoming requirements](https://developer.apple.com/news/upcoming-requirements/)).
- [TestFlight](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview):
  100 internal and 10,000 external testers, builds last 90 days.
- [Phased release](https://developer.apple.com/help/app-store-connect/update-your-app/release-a-version-update-in-phases):
  as said above.
- [Privacy manifest](https://developer.apple.com/documentation/bundleresources/privacy-manifest-files):
  the app only uses, of what asks a reason, its own settings (`CA92.1`), in `ios/Together/PrivacyInfo.xcprivacy`.
- [Export of encryption](https://developer.apple.com/help/app-store-connect/manage-app-information/overview-of-export-compliance):
  the app only uses the encryption of the system (HTTPS) and says so in its `Info.plist`.
- [Screenshots](https://developer.apple.com/help/app-store-connect/reference/screenshot-specifications):
  at least one of the medium iPhone with the island, without transparency.
- [Deleting accounts](https://developer.apple.com/support/offering-account-deletion-in-your-app/).
