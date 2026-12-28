import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The Kotlin bindings and libnonogram_ffi.so, which `boltffi pack android` writes.
val ffiCrate = rootProject.file("../crates/nonogram-ffi")
val ffiDist = ffiCrate.resolve("dist/android")

val packNative by tasks.registering(Exec::class) {
    description = "Builds libnonogram_ffi.so for arm64 and generates its Kotlin bindings."
    workingDir = ffiCrate
    // Rust's panic messages hold source paths. Keep the builder's home directory out of the app.
    environment("RUSTFLAGS", "--remap-path-prefix=${System.getProperty("user.home")}=~")
    commandLine("boltffi", "pack", "android", "--release", "--deny-skipped")
}

// The release key and its passwords stay outside the repository. Without them, release builds are unsigned.
val releaseKey = File(System.getProperty("user.home"), ".config/nonogram-release/keystore.properties")
    .takeIf(File::exists)
    ?.let { file -> Properties().apply { file.inputStream().use(::load) } }

android {
    namespace = "dev.nonogram"
    compileSdk {
        // Compose BOM 2026.12.00 needs API 37.1 or later.
        version = release(37) { minorApiLevel = 2 }
    }
    // Strips debug symbols from the native library.
    System.getenv("ANDROID_NDK_HOME")?.let {
        ndkPath = it
        ndkVersion = File(it).name
    }
    defaultConfig {
        applicationId = "zteffi.nonogram"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "0.1"
        ndk { abiFilters += "arm64-v8a" }
    }
    signingConfigs {
        if (releaseKey != null) {
            create("release") {
                storeFile = file(releaseKey.getProperty("storeFile"))
                storePassword = releaseKey.getProperty("storePassword")
                keyAlias = releaseKey.getProperty("keyAlias")
                keyPassword = releaseKey.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        release { signingConfig = signingConfigs.findByName("release") }
    }
    buildFeatures { compose = true }
    // Lists the languages in the phone's settings, where Android 13 and later can set this app's own.
    androidResources { generateLocaleConfig = true }
    // CheckViewModel logs timings; android.util.Log returns defaults in JVM tests.
    testOptions { unitTests.isReturnDefaultValues = true }
    sourceSets {
        getByName("main") {
            kotlin.directories.add(ffiDist.resolve("kotlin/dev").path)
            jniLibs.directories.add(ffiDist.resolve("jniLibs").path)
        }
    }
}

tasks.named("preBuild") { dependsOn(packNative) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.1")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.11.0")
}
