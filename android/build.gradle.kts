plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.android.test) apply false
    alias(libs.plugins.compose.compiler) apply false
    alias(libs.plugins.serialization) apply false
    alias(libs.plugins.baseline.profile) apply false
    alias(libs.plugins.ktlint) apply false
}

subprojects {
    apply(plugin = "org.jlleitschuh.gradle.ktlint")

    // What is made from the web is not held to the style of what is written here.
    configure<org.jlleitschuh.gradle.ktlint.KtlintExtension> {
        filter { exclude { "generated" in it.file.path } }
    }

    dependencyLocking { lockAllConfigurations() }
}
