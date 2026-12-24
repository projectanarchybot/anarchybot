import com.android.build.api.dsl.ApplicationExtension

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

    // The app of the phone and that of the watch are one app to the system, built and signed alike.
    // Each says only its namespace, its least version of the system and its number.
    plugins.withId("com.android.application") {
        // The key that signs a version for people is not in the repository: whoever releases gives it
        // in the environment. Without it the release build is left unsigned.
        val keystore: String? = System.getenv("ANARCHY_KEYSTORE")

        extensions.configure<ApplicationExtension> {
            compileSdk { version = release(37) { minorApiLevel = 1 } }
            defaultConfig {
                // The same in both, which is how the system lets the two talk.
                applicationId = "io.github.projectanarchybot.anarchybot"
                targetSdk = 36
                versionName = "0.1.0"
                testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
            }
            signingConfigs {
                if (keystore != null) {
                    create("release") {
                        storeFile = file(keystore)
                        storePassword = System.getenv("ANARCHY_KEYSTORE_PASSWORD")
                        keyAlias = System.getenv("ANARCHY_KEY_ALIAS")
                        keyPassword = System.getenv("ANARCHY_KEY_PASSWORD")
                    }
                }
            }
            buildTypes {
                getByName("release") {
                    isMinifyEnabled = true
                    isShrinkResources = true
                    proguardFiles(
                        getDefaultProguardFile("proguard-android-optimize.txt"),
                        rootProject.file("app/proguard-rules.pro"),
                    )
                    signingConfig = signingConfigs.findByName("release")
                }
            }
            compileOptions {
                sourceCompatibility = JavaVersion.VERSION_17
                targetCompatibility = JavaVersion.VERSION_17
            }
            buildFeatures { compose = true }
            // What the walks of both apps through their screens are made with.
            sourceSets.getByName("androidTest").kotlin.directories.add(rootProject.file("testing").path)
            packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }
            lint {
                warningsAsErrors = true
                abortOnError = true
                checkDependencies = true
                disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
            }
        }
    }
}
