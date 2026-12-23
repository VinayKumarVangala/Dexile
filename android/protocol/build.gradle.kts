plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.kotlin.serialization)
}

kotlin {
    jvmToolchain(17)
    compilerOptions.allWarningsAsErrors = true
}

dependencies {
    implementation(libs.serialization.json)
    testImplementation(kotlin("test"))
}

tasks.test {
    useJUnitPlatform()
    val shared = rootProject.layout.projectDirectory.dir("../protocol")
    inputs.dir(shared.dir("examples"))
    inputs.dir(shared.dir("schemas"))
    systemProperty("dexile.protocol", shared.asFile.path)
}
