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
   gh release download v1.4.2 --pattern stable.json --pattern SHA256SUMS
   ```

5. **Say what changed** in `stable.json`, in `changes.pt` and `changes.en`. Leave `serial` as it is:
   signing writes it.
6. **Sign and check** (from the folder `sign`):

   ```sh
   ../release/sign.sh sign ~/anarchy-main.key stable.json SHA256SUMS
   ../release/sign.sh check stable.json
   ```

7. **Upload** and publish:

   ```sh
   gh release upload v1.4.2 stable.json stable.json.sig SHA256SUMS.sig --clobber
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

## Stopping a version, or giving it to part of the servers

Both are said in `stable.json` of the newest release, which is signed again:

- `stopped`: versions no server is to take, like `["1.4.2"]`.
- `share`: of the servers, how many in a hundred are to take it on their own. It is written now and
  obeyed by a later version.

```sh
gh release download --pattern stable.json --pattern stable.json.sig   # the newest
# change stopped or share
../release/sign.sh sign ~/anarchy-main.key stable.json
gh release upload v1.4.2 stable.json stable.json.sig --clobber
```

A server refuses a file with a lower `serial` than one it has seen, so an old file cannot bring a
stopped version back.

## The programs for Mac

GitHub gives this repository no Mac machines now, so they are not built and a release goes out
without them; the summary of the run says so, and a server on a Mac finds nothing newer. When there
are machines again, set the repository variable `MAC_PACKAGES` to `yes`.

## The number of the contract

`CONTRACT` in `web/src/lib/protocol.ts` and `SPEAKS` in `crates/server/src/contract.rs` say which
contract the screen and the server speak; `LEAST_CONTRACT` and `LEAST` say the oldest one still
taken. Adding to the contract is free. To remove or change something, move the least numbers past the
contract that has it, which is only accepted six months after it was last published.
