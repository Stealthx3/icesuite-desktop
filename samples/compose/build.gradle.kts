// SPDX-License-Identifier: LGPL-2.1-or-later
// IceSuite Hello (Compose), from icesuite-release's samples/windows-compose (MIT): the smallest Compose Desktop
// app, which adds itself to Steam through icesuite-desktop's Kotlin binding. `gradle createDistributable`
// writes the app image to build/compose/binaries/main/app/IceSuiteHelloCompose/.
plugins {
    kotlin("jvm") version "2.2.20"
    id("org.jetbrains.kotlin.plugin.compose") version "2.2.20"
    id("org.jetbrains.compose") version "1.9.0"
}

dependencies {
    implementation(compose.desktop.currentOs)
    implementation("io.github.stealthx3.icesuite:icesuite-desktop:0.1.0")
}

kotlin {
    jvmToolchain(21)
}

compose.desktop {
    application {
        mainClass = "MainKt"
        nativeDistributions {
            packageName = "IceSuiteHelloCompose"
            packageVersion = "0.1.0"
        }
    }
}
