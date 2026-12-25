// SPDX-License-Identifier: LGPL-2.1-or-later
plugins {
    kotlin("jvm")
    application
}

repositories { mavenCentral() }

dependencies { implementation(rootProject) }

// Bytecode for Java 17, as IceBreaker targets; any newer JDK builds it.
java { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

application { mainClass.set("AbiTestKt") }
