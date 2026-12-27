package xyz.akhuzanmarket.app

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.MediaStore
import android.util.Base64
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.window.BackEvent
import android.window.OnBackAnimationCallback
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

class MainActivity : Activity() {
    lateinit var stage: Stage
        private set
    private var sysTop = 0
    private var sysBottom = 0
    private var backOn = false
    private var backCall: OnBackInvokedCallback? = null
    private var picking: ValueCallback<Array<Uri>>? = null
    private var shot: File? = null
    private var shotUri: Uri? = null
    private val pool = Executors.newSingleThreadExecutor()
    @Volatile private var sharedText = ""
    @Volatile private var sharedPics = listOf<Uri>()

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        if (BuildConfig.DEBUG) WebView.setWebContentsDebuggingEnabled(true)
        window.setDecorFitsSystemWindows(false)
        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= 29) { window.isNavigationBarContrastEnforced = false; window.isStatusBarContrastEnforced = false }
        window.setBackgroundDrawableResource(R.color.bg)
        stage = Stage(this)
        if (tooOld()) return
        setContentView(stage)
        bars()
        stage.setOnApplyWindowInsetsListener { _, w ->
            val s = w.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            val changed = s.top != sysTop || s.bottom != sysBottom
            sysTop = s.top; sysBottom = s.bottom
            stage.inset(s.bottom, w.getInsets(WindowInsets.Type.ime()).bottom)
            if (changed) stage.tellAll("insets", JSONObject(insetsJson()))
            WindowInsets.CONSUMED
        }
        Site.warm()
        stage.post { stage.begin(); if (!App.prefs.getBoolean("met", false)) stage.open(Site.url("hello.html")); take(intent) }
        Watch.plan(this)
    }

    /** 页面用到的写法要 90 以上的网页内核（2021 年春）。更旧的打不开，说清楚去哪里更新。 */
    private fun tooOld(): Boolean {
        val p = WebView.getCurrentWebViewPackage()
        if (Site.engine >= 90) return false
        old = true
        bars()
        val d = resources.displayMetrics.density
        fun text(t: String, size: Float, color: Int, bold: Boolean) = android.widget.TextView(this).apply {
            text = t; textSize = size; setTextColor(getColor(color)); gravity = android.view.Gravity.CENTER
            if (bold) typeface = android.graphics.Typeface.create(android.graphics.Typeface.DEFAULT, 650, false) else setLineSpacing(0f, 1.35f)
        }
        val col = android.widget.LinearLayout(this).apply {
            orientation = android.widget.LinearLayout.VERTICAL
            gravity = android.view.Gravity.CENTER
            setPadding((34 * d).toInt(), 0, (34 * d).toInt(), 0)
            setBackgroundColor(getColor(R.color.bg))
        }
        val go = text(App.w("oldGo"), 17f, R.color.accent_ink, true).apply {
            background = android.graphics.drawable.GradientDrawable().apply { cornerRadius = 27 * d; setColor(getColor(R.color.accent)) }
            setOnClickListener {
                val pkg = p?.packageName ?: "com.google.android.webview"
                runCatching { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("market://details?id=$pkg"))) }
                    .onFailure { Outside.open(this@MainActivity, "https://play.google.com/store/apps/details?id=$pkg") }
            }
        }
        val wide = android.widget.LinearLayout.LayoutParams.MATCH_PARENT
        col.addView(text(App.w("oldT"), 21f, R.color.ink, true))
        col.addView(text(App.w("oldS"), 16f, R.color.ink2, false), android.widget.LinearLayout.LayoutParams(wide, -2).apply { topMargin = (14 * d).toInt(); bottomMargin = (28 * d).toInt() })
        col.addView(go, android.widget.LinearLayout.LayoutParams(wide, (54 * d).toInt()))
        setContentView(col)
        return true
    }
    private var old = false

    fun insetsJson(): String {
        val d = resources.displayMetrics.density
        return JSONObject().put("top", (sysTop / d).toDouble()).put("bottom", (sysBottom / d).toDouble()).toString()
    }

    private fun bars() {
        val dark = resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES
        val both = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
        window.decorView // 安卓 11：先有了它，下面这一样才不是空的
        window.insetsController?.setSystemBarsAppearance(if (dark) 0 else both, both)
    }

    override fun onConfigurationChanged(c: Configuration) {
        super.onConfigurationChanged(c)
        theme.rebase()
        window.setBackgroundDrawableResource(R.color.bg)
        bars()
        stage.theme()
    }

    // ---- 返回：先收弹层，再退一屏，再回到第一个页签，最后离开

    fun back() {
        val p = stage.top()
        when {
            p != null && (p.holds || p.menu) -> p.tell("back")
            stage.depth() > 0 -> stage.pop()
            !stage.atHome() -> stage.home()
            else -> moveTaskToBack(true)
        }
    }

    /** 没有可退的就不接返回键，系统自己演回桌面的动画。 */
    fun syncBack() {
        if (Build.VERSION.SDK_INT < 33) return
        val want = !stage.atHome() || stage.top()?.let { it.holds || it.menu } == true
        if (want == backOn) return
        backOn = want
        val call = backCall ?: (if (Build.VERSION.SDK_INT >= 34) object : OnBackAnimationCallback {
            private fun can() = stage.depth() > 0 && stage.top()?.let { it.holds || it.menu } != true
            override fun onBackProgressed(e: BackEvent) { if (can()) stage.drag(e.progress) }
            override fun onBackCancelled() = stage.undrag()
            override fun onBackInvoked() = back()
        } else OnBackInvokedCallback { back() }).also { backCall = it }
        if (want) onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, call)
        else onBackInvokedDispatcher.unregisterOnBackInvokedCallback(call)
    }

    @Deprecated("API 30 to 32") override fun onBackPressed() = back()

    // ---- 从外面进来：Eravon 与钱包的回跳、通知、分享

    override fun onNewIntent(i: Intent) {
        super.onNewIntent(i)
        setIntent(i)
        if (!old) take(i)
    }

    private fun take(i: Intent) {
        if (Apk.landed(this, i)) return
        when (i.action) {
            Intent.ACTION_VIEW -> { val u = i.data ?: return; i.data = null; arrive(u) }
            Intent.ACTION_SEND, Intent.ACTION_SEND_MULTIPLE -> { gather(i); i.action = Intent.ACTION_MAIN; if (App.role != "buyer") stage.role("buyer"); stage.open(Site.url("request.html") + "?shared=" + System.currentTimeMillis()) }
        }
    }

    /** akhuzanmarket://open/<网站上的路径> 是网页送人回应用时用的地址，换回网站的地址再走。 */
    private fun arrive(raw: Uri) {
        val u = if (raw.scheme == "akhuzanmarket") Uri.parse(Site.ORIGIN + (raw.encodedPath ?: "/") + (raw.encodedQuery?.let { "?$it" } ?: "") + (raw.encodedFragment?.let { "#$it" } ?: "")) else raw
        if (!Site.ours(u)) return
        val p = stage.top()
        // 正等着签名的那一屏接得住就由它接着做，不另开一页
        val go = { stage.open(u.toString()) }
        if (p == null) return go()
        p.js("!!(window.AMApp && AMApp.returned(${JSONObject.quote(u.toString())}))") { if (it != "true") go() }
    }

    private fun gather(i: Intent) {
        sharedText = listOfNotNull(i.getStringExtra(Intent.EXTRA_SUBJECT), i.getStringExtra(Intent.EXTRA_TEXT)).joinToString("\n").take(4000)
        @Suppress("DEPRECATION")
        sharedPics = (if (i.action == Intent.ACTION_SEND_MULTIPLE) i.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM).orEmpty() else listOfNotNull(i.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)))
            .filter { it.scheme == "content" && it.authority?.startsWith(packageName) != true }.take(3)
    }

    /** 请求页来取分享进来的文字与图片，取一次就清。在网页的线程上调。 */
    fun takeShared(): String {
        val t = sharedText; val pics = sharedPics
        sharedText = ""; sharedPics = listOf()
        val a = JSONArray()
        for (u in pics) runCatching {
            val b = contentResolver.openInputStream(u)!!.use { it.readBytes() }.also { if (it.size > 16 shl 20) throw java.io.IOException("too large") }
            a.put(JSONObject().put("mime", contentResolver.getType(u) ?: "image/jpeg").put("data", Base64.encodeToString(b, Base64.NO_WRAP)))
        }
        return JSONObject().put("text", t).put("images", a).toString()
    }

    // ---- 选图与拍照

    fun choose(cb: ValueCallback<Array<Uri>>, p: WebChromeClient.FileChooserParams): Boolean {
        picking?.onReceiveValue(null)
        picking = cb
        val many = p.mode == WebChromeClient.FileChooserParams.MODE_OPEN_MULTIPLE
        val pics = p.acceptTypes.any { it.startsWith("image/") }
        val i = when {
            pics && p.isCaptureEnabled -> {
                val (f, u) = Files.shot(this)
                shot = f; shotUri = u
                Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, u).addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    .apply { clipData = android.content.ClipData.newRawUri(null, u) }
            }
            pics && Build.VERSION.SDK_INT >= 33 -> Intent(MediaStore.ACTION_PICK_IMAGES).setType("image/*").apply { if (many) putExtra(MediaStore.EXTRA_PICK_IMAGES_MAX, 9.coerceAtMost(MediaStore.getPickImagesMaxLimit())) }
            else -> Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType(if (pics) "image/*" else "*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, many)
        }
        return runCatching { @Suppress("DEPRECATION") startActivityForResult(i, if (pics && p.isCaptureEnabled) SHOT else PICK); true }.getOrElse { picking = null; cb.onReceiveValue(null); true }
    }

    @Deprecated("plain activity")
    override fun onActivityResult(req: Int, res: Int, data: Intent?) {
        val cb = picking ?: return
        picking = null
        if (res != RESULT_OK) return cb.onReceiveValue(null)
        if (req == SHOT) return cb.onReceiveValue(shot?.takeIf { it.length() > 0 }?.let { arrayOf(shotUri!!) })
        val c = data?.clipData
        cb.onReceiveValue(if (c != null) Array(c.itemCount) { c.getItemAt(it).uri } else data?.data?.let { arrayOf(it) })
    }

    // ---- 通知的许可

    fun askNotify() {
        App.prefs.edit().putBoolean("asked", true).apply()
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED && (!App.prefs.getBoolean("denied", false) || shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS)))
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 3)
        else if (JSONObject(Watch.state(this)).getBoolean("allowed")) stage.tell("notify", JSONObject().put("allowed", true))
        else runCatching { startActivity(Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, packageName)) }
    }

    override fun onRequestPermissionsResult(req: Int, p: Array<String>, r: IntArray) {
        if (req != 3) return
        val ok = r.firstOrNull() == PackageManager.PERMISSION_GRANTED
        App.prefs.edit().putBoolean("denied", !ok).apply()
        stage.tell("notify", JSONObject().put("allowed", ok))
    }

    // ----

    override fun onStart() { super.onStart(); App.front = true }
    override fun onStop() { super.onStop(); App.front = false }
    override fun onResume() {
        super.onResume()
        if (old) return
        Apk.back(this)
        stage.tell("resume")
    }
    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onTrimMemory(level: Int) { super.onTrimMemory(level); if (level == TRIM_MEMORY_RUNNING_CRITICAL || level >= TRIM_MEMORY_MODERATE) stage.trim() }
    override fun onDestroy() { stage.close(); pool.shutdown(); super.onDestroy() }

    companion object { private const val PICK = 1; private const val SHOT = 2 }
}
