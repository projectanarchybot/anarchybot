# The app in the Play Store

Nothing here is sent by itself. These are the steps of whoever takes care of the app.

## Once

1. Open a Play Console account. A personal one made after 2023-11-13 needs a closed test with 12 testers for 14 days in a row before the app can go to everybody.
2. Finish the developer verification of Google, in force in Brazil since 2026-09-30, and register the package `io.github.projectanarchybot.anarchybot`, also for the APK given outside the store.
3. Make the **upload key**, on your own computer, and keep it out of the repository:

   ```sh
   keytool -genkeypair -keystore anarchy-upload.jks -alias upload -keyalg RSA -keysize 4096 -validity 10000
   ```

   It only proves who sends. The key that signs what people install is made and kept by Google (**Play App Signing**, which a new app has by default). It is another one than the key of the APK outside the store, unless you choose to give Google that one when the app is created: only then can a phone change between the two without installing again.
4. In the repository, in Settings → Secrets and variables → Actions: `PLAY_UPLOAD_KEYSTORE` (the file in base64: `base64 -w0 anarchy-upload.jks`), `PLAY_UPLOAD_KEYSTORE_PASSWORD`, `PLAY_UPLOAD_KEY_ALIAS`, `PLAY_UPLOAD_KEY_PASSWORD`.

## Each version

1. In Actions, run **Store** on `main`. Without the secrets it makes nothing.
2. Download `bundles-for-the-store`: the phone's and the watch's. Send the phone's to the phone track and the watch's to the Wear OS track.
3. The pictures and texts are in [listing.md](listing.md), the forms in [forms.md](forms.md), the server for the review in [reviewer.md](reviewer.md), the privacy policy in [privacy.md](privacy.md).

A version number is sent once: the next sending needs a newer version in `Cargo.toml`.

## What Google may question

- **Reports of AI answers** reach the developer only once the project has the address that receives them (`ADDRESS` in `crates/server/src/maker.rs`, [reports](../denuncias.md)); until then only whoever takes care of the server.
- **Data in transit** is not always encrypted: a server on the home network may be plain HTTP.
- **Deleting an account without the app** is done on the person's own server or by whoever takes care of it: the project holds no accounts.
