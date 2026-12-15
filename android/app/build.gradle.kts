plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.postal2.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.postal2.app"
        minSdk = 26
        targetSdk = 35
        // Cada build de CI tiene un número mayor, así Android instala la nueva versión encima de la anterior.
        versionCode = System.getenv("GITHUB_RUN_NUMBER")?.toIntOrNull() ?: 1
        versionName = "0.1.0"
        ndk { abiFilters += listOf("arm64-v8a") }
    }

    // Firma fija: el keystore va en el repo (es una clave de depuración, no de publicación).
    // Así todas las compilaciones tienen la misma firma y Android permite instalar encima.
    signingConfigs {
        getByName("debug") {
            storeFile = file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
    }

    // Keep native symbols in the APK so crash backtraces can be symbolized (diagnostic).
    packaging {
        jniLibs { keepDebugSymbols += listOf("**/*.so") }
    }

    buildTypes {
        release { isMinifyEnabled = false }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
}

dependencies {
    implementation("androidx.activity:activity:1.9.3")
}
