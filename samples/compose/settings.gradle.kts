// SPDX-License-Identifier: LGPL-2.1-or-later
pluginManagement {
    repositories { gradlePluginPortal(); mavenCentral(); google() }
}
dependencyResolutionManagement {
    repositories { mavenCentral(); google() }
}
rootProject.name = "IceSuiteHelloCompose"
// The Kotlin binding from this checkout, as an app would take the published one.
includeBuild("../../bindings/kotlin")
