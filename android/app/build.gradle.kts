plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Kunci tanda tangan berada di luar repo. Tanpa variabel ini paket rilis
// tidak ditandatangani, jadi tidak pernah diam-diam memakai kunci lain.
val keystore: String? = System.getenv("MUSE_AIO_KEYSTORE")?.takeIf { it.isNotBlank() }
val buildRoot: String? = System.getenv("MUSE_AIO_ANDROID_BUILD")?.takeIf { it.isNotBlank() }
if (buildRoot != null) layout.buildDirectory.set(file("$buildRoot/app"))

android {
    namespace = "app.museallinone.android"
    compileSdk = 35
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "app.museallinone.android"
        // Android 10: System WebView berhenti diperbarui di bawah ini, dan
        // unduhan bisa disimpan tanpa izin penyimpanan.
        minSdk = 29
        targetSdk = 35
        versionCode = 500
        versionName = "0.5.0"
        resourceConfigurations += listOf("in", "en")
    }

    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storeType = "PKCS12"
                storePassword = System.getenv("MUSE_AIO_KEYSTORE_PASSWORD")
                keyAlias = "muse-all-in-one"
                keyPassword = System.getenv("MUSE_AIO_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.findByName("release")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // HP asli saja; x86_64 hanya untuk emulator (paket debug).
            ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a") }
        }
        debug {
            applicationIdSuffix = System.getenv("MUSE_AIO_ID_SUFFIX") ?: ".debug"
            versionNameSuffix = "-debug"
        }
    }

    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    packaging { resources { excludes += listOf("/META-INF/**", "/kotlin/**", "**/*.kotlin_builtins", "DebugProbesKt.bin") } }
    dependenciesInfo { includeInApk = false }
    lint {
        abortOnError = true
        checkReleaseBuilds = true
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.12.1")
}
