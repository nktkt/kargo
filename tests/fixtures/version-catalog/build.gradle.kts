plugins { kotlin("jvm") version "2.0.20" }
dependencies {
  implementation(libs.ktor.server.core)
  implementation(libs.ktor.server.netty)
  implementation(libs.logback.classic)
  testImplementation(libs.junit.jupiter)
}
