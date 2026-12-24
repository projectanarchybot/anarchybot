plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
}

// What the two apps have in common is in the build file of the root.
android {
    namespace = "anarchy.watch"
    defaultConfig {
        minSdk = 30
        // Apart from that of the phone, since a store takes one number for each file of an app.
        versionCode = 1_000_001
    }
}

kotlin { compilerOptions { allWarningsAsErrors = true } }

dependencies {
    implementation(project(":shared"))
    implementation(libs.activity.compose)
    implementation(libs.core)
    implementation(libs.wear.compose)
    implementation(libs.wear.remote)
    implementation(libs.wear.input)
    implementation(libs.wear.phone)
    implementation(libs.wear.ongoing)
    implementation(libs.tiles)
    implementation(libs.protolayout)
    implementation(libs.complications)
    implementation(libs.concurrent.futures)
    implementation(libs.play.wearable)

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.rules)
    androidTestImplementation(libs.test.junit)
    debugImplementation(libs.compose.test.manifest)
}
