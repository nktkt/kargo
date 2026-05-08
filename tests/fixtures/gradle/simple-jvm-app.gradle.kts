plugins {
    kotlin("jvm") version "2.0.20"
    application
}

group = "com.example"
version = "0.1.0"

repositories {
    mavenCentral()
}

kotlin {
    jvmToolchain(17)
}

application {
    mainClass.set("com.example.AppKt")
}

dependencies {
    implementation("io.ktor:ktor-server-core:2.3.12")
    testImplementation("org.junit.jupiter:junit-jupiter:5.10.2")
}

tasks.test {
    useJUnitPlatform()
}
