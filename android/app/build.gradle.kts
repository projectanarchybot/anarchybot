plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
    alias(libs.plugins.serialization)
    alias(libs.plugins.baseline.profile)
}

// What the two apps have in common is in the build file of the root.
android {
    namespace = "anarchy.app"
    defaultConfig {
        minSdk = 28
        versionCode = 1
    }
}

kotlin { compilerOptions { allWarningsAsErrors = true } }

baselineProfile {
    saveInSrc = true
}

dependencies {
    implementation(project(":shared"))
    implementation(libs.activity.compose)
    implementation(libs.core)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.zxing)
    implementation(libs.unifiedpush)
    implementation(libs.profileinstaller)
    implementation(libs.media3.session)
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.okhttp)
    implementation(libs.car.app)
    implementation(libs.car.app.projected)
    implementation(libs.telecom)
    implementation(libs.play.wearable)
    baselineProfile(project(":benchmark"))

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.rules)
    androidTestImplementation(libs.test.junit)
    androidTestImplementation(libs.uiautomator)
    debugImplementation(libs.compose.test.manifest)
}
