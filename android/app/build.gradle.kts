plugins {
    id("com.android.application")
}

android {
    namespace = "app.pocketdeck.shell"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.pocketdeck.shell"
        minSdk = 30
        targetSdk = 35
        versionCode = 500
        versionName = "0.5.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}
