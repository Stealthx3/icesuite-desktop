// SPDX-License-Identifier: LGPL-2.1-or-later
// The Kotlin (JVM) binding: a JNA interface to libicesuite_desktop.so.1 and a class that owns the context.
plugins {
    kotlin("jvm") version "2.2.21"
    `java-library`
}

group = "io.github.stealthx3.icesuite"
version = "1.1.0"

repositories { mavenCentral() }

dependencies {
    // Apache-2.0 OR LGPL-2.1-or-later; IceBreaker's desktop build already ships JNA 5.14.
    api("net.java.dev.jna:jna:5.14.0")
    testImplementation(kotlin("test"))
    // test-only: reading the IceCaps fixtures' expected links
    testImplementation("org.json:json:20240303")
}

tasks.test {
    useJUnitPlatform()
    // scripts/gate-abi.sh sets ISD_LIB_DIR to the folder holding libicesuite_desktop.so
    systemProperty("jna.library.path", listOfNotNull(System.getenv("ISD_LIB_DIR"), System.getenv("ICECAPS_LIB_DIR")).joinToString(":"))
    System.getenv("ICECAPS_FIXTURES")?.let { environment("ICECAPS_FIXTURES", it) }
    testLogging { events("passed", "failed"); showStandardStreams = false }
}

// Bytecode for Java 17, as IceBreaker targets; any newer JDK builds it.
java { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
