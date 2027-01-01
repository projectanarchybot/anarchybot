plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.compose.compiler)
    alias(libs.plugins.serialization)
}

android {
    namespace = "anarchy.shared"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    defaultConfig {
        minSdk = 28
        consumerProguardFiles("consumer-rules.pro")
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    lint {
        warningsAsErrors = true
        abortOnError = true
        // A newer version of a library is not a defect of this code, and would fail a build that did not change.
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
}

kotlin { compilerOptions { allWarningsAsErrors = true } }

/** The words, colours, icons, faces, mark and marks of companies of the web, written again as Kotlin and resources. */
abstract class FromWeb : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val generator: RegularFileProperty

    @get:OutputDirectory
    abstract val kotlin: DirectoryProperty

    @get:OutputDirectory
    abstract val resources: DirectoryProperty

    @get:Internal
    abstract val work: DirectoryProperty

    @get:Inject
    abstract val exec: ExecOperations

    @get:Inject
    abstract val files: FileSystemOperations

    @TaskAction
    fun make() {
        val made = work.get().asFile
        exec.exec { commandLine("node", generator.get().asFile.path, made.path) }
        files.sync { from(made.resolve("kotlin")).into(kotlin) }
        files.sync { from(made.resolve("res")).into(resources) }
    }
}

val repository = rootDir.parentFile
val fromWeb =
    tasks.register<FromWeb>("fromWeb") {
        sources.from(
            repository.resolve("native"),
            repository.resolve("web/src/lib/words"),
            repository.resolve("web/src/lib/apps.ts"),
            repository.resolve("web/src/lib/protocol.ts"),
            repository.resolve(".github/scripts/contract.mjs"),
            repository.resolve("web/src/app.css"),
            repository.resolve("web/src/brands"),
            repository.resolve("web/src/ui"),
            repository.resolve("web/src/opening"),
            repository.resolve("web/src/scene"),
            repository.resolve("web/public/icon.svg"),
            repository.resolve("web/src/shop/table.ts"),
            repository.resolve("web/src/skills/looks.ts"),
            repository.resolve("web/src/things"),
            repository.resolve("crates/core/src/services.json"),
            repository.resolve("crates/server/src/anywhere/mod.rs"),
        )
        generator.set(repository.resolve("native/from-web.mjs"))
        work.set(layout.buildDirectory.dir("from-web"))
    }

androidComponents {
    onVariants { variant ->
        variant.sources.kotlin?.addGeneratedSourceDirectory(fromWeb, FromWeb::kotlin)
        variant.sources.res?.addGeneratedSourceDirectory(fromWeb, FromWeb::resources)
    }
}

dependencies {
    api(platform(libs.compose.bom))
    api(libs.compose.ui)
    api(libs.compose.foundation)
    api(libs.coroutines)
    api(libs.serialization)
    api(libs.okhttp)
    implementation(libs.core)
    implementation(libs.play.wearable)

    testImplementation(libs.junit)
}

// The names of the contract are read from the server, and the client is tried against the real one.
tasks.withType<Test>().configureEach {
    systemProperty("repository", repository.path)
    testLogging {
        events("failed")
        exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
}
