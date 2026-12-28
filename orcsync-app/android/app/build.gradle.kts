import java.io.FileInputStream
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

val keystorePropertiesFile = rootProject.file("key.properties")
val keystoreProperties = Properties().apply {
    if (keystorePropertiesFile.exists()) {
        FileInputStream(keystorePropertiesFile).use { load(it) }
    }
}

fun releaseSigningProp(propName: String, envName: String): String? {
    val fromFile = keystoreProperties.getProperty(propName)?.trim()
    if (!fromFile.isNullOrEmpty()) return fromFile
    val fromEnv = System.getenv(envName)?.trim()
    if (!fromEnv.isNullOrEmpty()) return fromEnv
    return null
}

val releaseStoreFilePath = releaseSigningProp("storeFile", "ORCSYNC_KEYSTORE_PATH")
val releaseStorePassword = releaseSigningProp("storePassword", "ORCSYNC_KEYSTORE_PASSWORD")
val releaseKeyAlias = releaseSigningProp("keyAlias", "ORCSYNC_KEY_ALIAS")
val releaseKeyPassword = releaseSigningProp("keyPassword", "ORCSYNC_KEY_PASSWORD")
val hasReleaseSigning =
    releaseStoreFilePath != null &&
        releaseStorePassword != null &&
        releaseKeyAlias != null &&
        releaseKeyPassword != null

android {
    namespace = "com.orcsync.orcsync_app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "org.orcsoftware.orcsync"
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        // Keep packaged native ABIs aligned with liborcsync_core.so in src/main/jniLibs/ so
        // Play Store .aab builds never ship Flutter engine ABIs missing the Rust core library.
        val configuredAbis = (project.findProperty("orcsyncAndroidAbis")?.toString() ?: "arm64-v8a")
            .split(",")
            .map { it.trim() }
            .filter { it.isNotEmpty() }
        ndk {
            abiFilters += configuredAbis
        }
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = rootProject.file(releaseStoreFilePath!!)
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            // Enable R8 code shrinking and resource shrinking for release builds (ADR-0010 D7).
            isMinifyEnabled = true
            isShrinkResources = true
            // Include native symbol tables in Play Store .aab bundles for crash symbolication.
            ndk {
                debugSymbolLevel = "SYMBOL_TABLE"
            }
            signingConfig = if (hasReleaseSigning) {
                signingConfigs.getByName("release")
            } else {
                logger.warn(
                    "ORCSync release signing is not configured (set android/key.properties or ORCSYNC_KEYSTORE_* env vars); using debug key for local/dev APK only."
                )
                signingConfigs.getByName("debug")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

dependencies {
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
}

val verifyReleaseSigningForStore by tasks.registering {
    group = "verification"
    description = "Prevents Play Store release bundles from being signed with the debug keystore (ADR-0010 D7)."
    doLast {
        if (!hasReleaseSigning) {
            throw GradleException(
                "Release keystore is required for Play Store release bundles / strict release builds.\n" +
                    "Configure android/key.properties (storeFile, storePassword, keyAlias, keyPassword) or set " +
                    "ORCSYNC_KEYSTORE_PATH, ORCSYNC_KEYSTORE_PASSWORD, ORCSYNC_KEY_ALIAS, ORCSYNC_KEY_PASSWORD."
            )
        }
    }
}

val requireStrictReleaseSigning =
    (project.findProperty("orcsyncRequireReleaseSigning")?.toString()?.equals("true", ignoreCase = true) == true) ||
        (System.getenv("ORCSYNC_REQUIRE_RELEASE_SIGNING")?.equals("true", ignoreCase = true) == true)

tasks.matching {
    it.name.contains("BundleRelease", ignoreCase = true) ||
        it.name.equals("bundleRelease", ignoreCase = true) ||
        (requireStrictReleaseSigning && it.name.equals("assembleRelease", ignoreCase = true))
}.configureEach {
    dependsOn(verifyReleaseSigningForStore)
}

val verifyAndroidCoreLib by tasks.registering {
    group = "verification"
    description = "Verifies that liborcsync_core.so has been compiled into jniLibs."
    val coreLib = layout.projectDirectory.file("src/main/jniLibs/arm64-v8a/liborcsync_core.so")
    doLast {
        if (!coreLib.asFile.exists()) {
            throw GradleException(
                "Missing native library: ${coreLib.asFile}\n" +
                    "Build it from the repository root first with:\n" +
                    "  make android-core\n" +
                    "(or: ./scripts/build-android-core.sh --core-only)"
            )
        }
    }
}

tasks.matching { it.name == "preBuild" }.configureEach {
    dependsOn(verifyAndroidCoreLib)
}
