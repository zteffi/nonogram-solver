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
    commandLine("boltffi", "pack", "android", "--release", "--deny-skipped")
}

android {
    namespace = "dev.nonogram"
    compileSdk {
        // Compose BOM 2026.12.00 needs API 37.1 or later.
        version = release(37) { minorApiLevel = 2 }
    }
    defaultConfig {
        applicationId = "zteffi.nonogram"
        minSdk = 29
        targetSdk = 37
        versionCode = 1
        versionName = "0.1"
        ndk { abiFilters += "arm64-v8a" }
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
