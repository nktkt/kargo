plugins {
    kotlin("jvm") version "2.0.20"
}

group = "com.example.tripled"
version = "0.3.0"

repositories {
    mavenCentral()
}

kotlin {
    jvmToolchain(17)
}

dependencies {
    implementation("io.ktor", "ktor-server-core", "2.3.12")
    implementation("io.ktor", "ktor-server-netty", "2.3.12")
    api("org.jetbrains.kotlinx", "kotlinx-serialization-json", "1.6.3")
    testImplementation("org.junit.jupiter", "junit-jupiter", "5.10.2")
}

tasks.test {
    useJUnitPlatform()
}
