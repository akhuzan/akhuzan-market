import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

layout.buildDirectory.set(rootProject.layout.projectDirectory.dir("target/app"))

val version = Properties().apply { rootProject.file("version.properties").inputStream().use { load(it) } }
val siteDir = layout.buildDirectory.dir("site")

// 页面从仓库的 web/ 做出来：去掉网页的顶栏、页脚与菜单，换上应用的样式与脚本，几份脚本合成一份
val site = tasks.register<Exec>("site") {
    val repo = rootDir.parentFile
    inputs.dir(File(repo, "web"))
    inputs.dir(File(rootDir, "site"))
    inputs.file(File(rootDir, "tools/build-site.mjs"))
    inputs.file(rootProject.file("version.properties"))
    outputs.dir(siteDir)
    workingDir = rootDir
    commandLine("node", "tools/build-site.mjs", siteDir.get().asFile.path)
}

android {
    namespace = "xyz.akhuzanmarket.app"
    compileSdk = 35
    buildToolsVersion = "35.0.1"

    defaultConfig {
        applicationId = "xyz.akhuzanmarket.app"
        minSdk = 30
        targetSdk = 35
        // 验收更新时编一个更新的：-PappCode=2 -PappName=0.1.1
        versionCode = (findProperty("appCode") as String? ?: version.getProperty("code")).toInt()
        versionName = findProperty("appName") as String? ?: version.getProperty("name")
        resourceConfigurations += listOf("zh", "en", "es", "ar", "fr", "in")
    }

    // 签名钥不在仓库里：发版的机器用环境变量给出它的位置与口令，没给就出未签名的包
    val store = System.getenv("AKHUZAN_KEYSTORE")
    if (store != null) signingConfigs.create("release") {
        storeFile = File(store)
        storePassword = System.getenv("AKHUZAN_KEYSTORE_PASS")
        keyAlias = System.getenv("AKHUZAN_KEY_ALIAS") ?: "akhuzan"
        keyPassword = System.getenv("AKHUZAN_KEY_PASS") ?: System.getenv("AKHUZAN_KEYSTORE_PASS")
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (store != null) signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures { buildConfig = true }
    sourceSets["main"].assets.srcDir(siteDir)
    lint { checkReleaseBuilds = false }
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
}

kotlin { compilerOptions { jvmTarget.set(JvmTarget.JVM_17) } }

tasks.named("preBuild") { dependsOn(site) }
