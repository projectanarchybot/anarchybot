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
    }
    // Where the app came from, which is how it gets a newer one (src/direct and src/store).
    flavorDimensions += "where"
    productFlavors {
        create("direct") { dimension = "where" }
        create("store") { dimension = "where" }
    }
    // The profile of the start is taken on the direct one, and both are built with it.
    sourceSets
        .maybeCreate("storeRelease")
        .baselineProfiles.directories
        .add("src/directRelease/generated/baselineProfiles")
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
        "money Money 2 2 110 110 true",
        "week Week 4 4 250 180 true",
        "morning Morning 4 2 250 110 false",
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
        // The two builds that are measured have a way in for the measure (src/measured).
        if (variant.buildType == "benchmarkRelease" || variant.buildType == "nonMinifiedRelease") {
            variant.sources.manifests.addStaticManifestFile("src/measured/AndroidManifest.xml")
            variant.sources.kotlin?.addStaticSourceDirectory("src/measured/kotlin")
        }
    }
}

dependencies {
    implementation(project(":shared"))
    implementation(libs.activity.compose)
    implementation(libs.core)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.unifiedpush)
    implementation(libs.profileinstaller)
    implementation(libs.media3.session)
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.okhttp)
    implementation(libs.car.app)
    implementation(libs.car.app.projected)
    implementation(libs.telecom)
    implementation(libs.glance)
    implementation(libs.window)
    implementation(libs.work)
    implementation(libs.play.wearable)
    "storeImplementation"(libs.play.update)
    baselineProfile(project(":benchmark"))

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.rules)
    androidTestImplementation(libs.test.junit)
    androidTestImplementation(libs.uiautomator)
    debugImplementation(libs.compose.test.manifest)
}
