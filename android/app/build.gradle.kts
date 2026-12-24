plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.compose.compiler)
    alias(libs.plugins.serialization)
    alias(libs.plugins.baseline.profile)
}

// The key that signs a version for people is not in the repository: whoever releases gives it in the
// environment. Without it the release build is left unsigned.
val keystore: String? = System.getenv("ANARCHY_KEYSTORE")

android {
    namespace = "anarchy.app"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    defaultConfig {
        applicationId = "io.github.projectanarchybot.anarchybot"
        minSdk = 28
        targetSdk = 36
        versionCode = 1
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
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    packaging { resources.excludes += "/META-INF/{AL2.0,LGPL2.1}" }
    lint {
        warningsAsErrors = true
        abortOnError = true
        checkDependencies = true
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }
}

kotlin { compilerOptions { allWarningsAsErrors = true } }

baselineProfile {
    saveInSrc = true
}

/**
 * The widgets: the name, the cells it takes at first, the least it may be made in dp and whether it
 * asks something when put on the screen. The system wants a file and a declaration for each.
 */
val declaredWidgets =
    listOf(
        "ask Ask 2 2 110 40 true",
        "bot Bot 2 2 110 110 true",
        "bots Team 4 2 180 110 false",
        "waiting Waiting 4 2 250 110 true",
        "day Day 2 2 110 110 true",
        "tasks Tasks 4 2 180 110 false",
        "habit Habit 2 2 110 110 false",
        "medicine Medicine 2 2 110 110 false",
        "parcel Parcel 2 2 110 110 false",
        "bill Bill 4 2 250 110 true",
        "menu Menu 4 2 250 110 false",
        "shopping Shopping 4 4 250 180 false",
        "board Board 4 4 250 180 true",
        "progress Progress 4 2 250 110 true",
    )

abstract class DeclareWidgets : DefaultTask() {
    @get:Input
    abstract val widgets: ListProperty<String>

    @get:OutputDirectory
    abstract val resources: DirectoryProperty

    @get:OutputFile
    abstract val manifest: RegularFileProperty

    @TaskAction
    fun make() {
        val folder = resources.get().asFile.resolve("xml")
        folder.mkdirs()
        val receivers =
            widgets.get().joinToString("") { line ->
                val (name, kind, wide, high, leastWide, leastHigh, asks) = Widget(line.split(' '))
                val written = provider(name, wide.toInt(), high.toInt(), leastWide, leastHigh, asks.toBoolean())
                folder.resolve("widget_$name.xml").writeText(written)
                """
                <receiver android:name="anarchy.app.widgets.${kind}Receiver" android:exported="false" android:label="@string/widgetName_$name">
                    <intent-filter><action android:name="android.appwidget.action.APPWIDGET_UPDATE" /></intent-filter>
                    <meta-data android:name="android.appwidget.provider" android:resource="@xml/widget_$name" />
                </receiver>
                """
            }
        manifest.get().asFile.writeText(
            """<manifest xmlns:android="http://schemas.android.com/apk/res/android"><application>$receivers</application></manifest>""",
        )
    }

    private class Widget(
        private val parts: List<String>,
    ) {
        operator fun component1() = parts[0]

        operator fun component2() = parts[1]

        operator fun component3() = parts[2]

        operator fun component4() = parts[3]

        operator fun component5() = parts[4]

        operator fun component6() = parts[5]

        operator fun component7() = parts[6]
    }

    private fun provider(
        name: String,
        wide: Int,
        high: Int,
        leastWide: String,
        leastHigh: String,
        asks: Boolean,
    ): String {
        val configure =
            if (asks) {
                """android:configure="anarchy.app.widgets.ConfigureActivity" android:widgetFeatures="reconfigurable""""
            } else {
                ""
            }
        return """<?xml version="1.0" encoding="utf-8"?>
<appwidget-provider xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools"
    android:description="@string/widgetAbout_$name"
    android:initialLayout="@layout/glance_default_loading_layout"
    android:minWidth="${if (wide == 4) 250 else 110}dp"
    android:minHeight="${if (high == 4) 250 else 110}dp"
    android:minResizeWidth="${leastWide}dp"
    android:minResizeHeight="${leastHigh}dp"
    android:targetCellWidth="$wide"
    android:targetCellHeight="$high"
    android:previewImage="@mipmap/launcher"
    android:resizeMode="horizontal|vertical"
    android:updatePeriodMillis="0"
    android:widgetCategory="home_screen"
    $configure
    tools:targetApi="31" />
"""
    }
}

androidComponents {
    onVariants { variant ->
        val declared =
            tasks.register<DeclareWidgets>("declare${variant.name.replaceFirstChar(Char::uppercase)}Widgets") {
                widgets.set(declaredWidgets)
            }
        variant.sources.res?.addGeneratedSourceDirectory(declared, DeclareWidgets::resources)
        variant.sources.manifests.addGeneratedManifestFile(declared, DeclareWidgets::manifest)
    }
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
    implementation(libs.glance)
    implementation(libs.work)
    baselineProfile(project(":benchmark"))

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.rules)
    androidTestImplementation(libs.test.junit)
    androidTestImplementation(libs.uiautomator)
    debugImplementation(libs.compose.test.manifest)
}
