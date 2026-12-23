plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

android {
    namespace = "dev.dexile.app"
    compileSdk = 37

    defaultConfig {
        applicationId = "dev.dexile.app"
        minSdk = 26
        // Stays at 36 until local-network permission changes are tested. See platform-support.md.
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    // The release key is never in Git. Without it, release builds are left unsigned.
    val releaseKey = providers.environmentVariable("DEXILE_KEYSTORE").orNull
    if (releaseKey != null) {
        val password = providers.environmentVariable("DEXILE_KEYSTORE_PASSWORD").get()
        signingConfigs.create("release") {
            storeFile = file(releaseKey)
            storePassword = password
            keyAlias = "dexile"
            keyPassword = password
        }
        buildTypes.getByName("release") { signingConfig = signingConfigs.getByName("release") }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    lint {
        warningsAsErrors = true
        // These depend on what was released recently, not on this code.
        disable += setOf("OldTargetApi", "GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }
}

dependencies {
    implementation(project(":protocol"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.activity.compose)
    implementation(libs.serialization.json)
    implementation(libs.coroutines.android)
    implementation(libs.okhttp)
    implementation(libs.zxing)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.lifecycle.viewmodel.compose)
    implementation(libs.lifecycle.runtime.compose)
    testImplementation(kotlin("test-junit"))
    // Compose brings in an older version whose lint checks do not run with this Android plugin.
    implementation(libs.lifecycle.runtime)
}
