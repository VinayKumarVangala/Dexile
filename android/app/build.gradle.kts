plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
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
    // Compose brings in an older version whose lint checks do not run with this Android plugin.
    implementation(libs.lifecycle.runtime)
}
