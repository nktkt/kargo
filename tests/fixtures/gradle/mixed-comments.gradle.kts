// Top-level build script for the mixed-comments fixture.
/*
 * This file intentionally scatters comments around dependency
 * declarations to exercise kargo's comment-stripping logic.
 */

plugins {
    kotlin("jvm") version "2.0.20" // pinned Kotlin version
}

group = "com.example.comments"
version = "0.4.0"

repositories {
    mavenCentral() // public artifacts
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    // Core HTTP server
    implementation("io.ktor:ktor-server-core:2.3.12")
    /* Netty engine — required at runtime */
    implementation("io.ktor:ktor-server-netty:2.3.12")
    // implementation("io.ktor:ktor-server-cio:2.3.12") // disabled: alternative engine
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.6.3") /* serialization */
    testImplementation("org.junit.jupiter:junit-jupiter:5.10.2") // JUnit 5
}

tasks.test {
    useJUnitPlatform()
}
