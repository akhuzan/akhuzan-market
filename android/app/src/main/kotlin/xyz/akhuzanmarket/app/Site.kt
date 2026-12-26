package xyz.akhuzanmarket.app

import android.net.Uri
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import java.io.ByteArrayInputStream
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors

/**
 * 网站的地址、包里的页面与公开数据的本机存底。
 *
 * 页面以网站自己的地址打开，静态文件由安装包给出，其余（接口、图片）照常走网络。
 * 公开数据（data 目录下的 JSON）先给存底再去问新的：打开一页不必等网络，断网也能看上次读到的。
 */
object Site {
    const val HOST = "akhuzanmarket.xyz"
    const val ORIGIN = "https://$HOST"
    private const val FRESH = 45_000L
    /** 押金与余量决定能不能付款：页面隔几秒看一次，存底不能比它旧太多。 */
    private const val LIVE = 4_000L
    private const val WAIT = 6_000

    private val pool = Executors.newFixedThreadPool(3)
    private val busy = ConcurrentHashMap<String, Boolean>()
    @Volatile var strict = 0L

    fun url(page: String): String = ORIGIN + (if (App.lang == "zh") "/" else "/${App.lang}/") + page

    fun ours(u: Uri) = u.scheme == "https" && u.host == HOST && (u.port == -1 || u.port == 443)

    /** 调试包可以把本机的请求指到这台电脑上的演示服务器；发布包里没有这条路。 */
    fun server(): String {
        if (!BuildConfig.DEBUG) return ORIGIN
        val v = runCatching {
            Runtime.getRuntime().exec(arrayOf("getprop", "debug.akhuzan.server")).inputStream.bufferedReader().readText().trim()
        }.getOrDefault("")
        return v.ifEmpty { ORIGIN }
    }

    fun answer(r: WebResourceRequest): WebResourceResponse? {
        val u = r.url
        if (!ours(u) || r.method != "GET") return null
        val path = (u.path ?: "/").trimStart('/')
        if (path.startsWith("api/") || path.startsWith("img/")) return null
        if (path.startsWith("data/")) return if (path.endsWith(".json")) data(path) else null
        val name = if (path.isEmpty() || path.endsWith("/")) path + "index.html" else path
        return asset(name)
    }

    private fun asset(name: String): WebResourceResponse? {
        val s = try { App.it.assets.open("site/" + if (name == "app.css" && engine < 111) "app-old.css" else name) } catch (e: Exception) { return null }
        val head = HashMap<String, String>()
        head["Cache-Control"] = if (name.endsWith(".html")) "no-cache" else "max-age=31536000"
        head["X-Content-Type-Options"] = "nosniff"
        head["Content-Security-Policy"] = if (name == "rank-sandbox.js") "default-src 'none'; script-src 'unsafe-eval'; connect-src 'none'"
        else "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self'; " +
            "connect-src 'self' blob: https:; worker-src 'self'; base-uri 'none'; form-action 'self'; frame-src 'none'; object-src 'none'"
        return WebResourceResponse(mime(name), if (text(name)) "utf-8" else null, 200, "OK", head, s)
    }

    /** 系统网页内核的大版本号。 */
    val engine: Int by lazy { android.webkit.WebView.getCurrentWebViewPackage()?.versionName?.substringBefore('.')?.toIntOrNull() ?: 0 }

    private fun text(n: String) = n.substringAfterLast('.') in setOf("html", "js", "css", "json", "svg", "txt", "webmanifest")
    private fun mime(n: String) = when (n.substringAfterLast('.')) {
        "html" -> "text/html"; "js" -> "text/javascript"; "css" -> "text/css"; "json" -> "application/json"; "svg" -> "image/svg+xml"
        "png" -> "image/png"; "ico" -> "image/x-icon"; "woff2" -> "font/woff2"; "wasm" -> "application/wasm"; else -> "text/plain"
    }

    // ---- 公开数据

    private fun box(path: String): File {
        val h = MessageDigest.getInstance("SHA-256").digest(path.toByteArray()).joinToString("") { "%02x".format(it) }
        return File(File(App.it.cacheDir, "data").apply { mkdirs() }, h)
    }

    private fun data(path: String): WebResourceResponse? {
        val f = box(path)
        val now = System.currentTimeMillis()
        if (f.exists() && f.lastModified() >= strict) {
            if (now - f.lastModified() > (if (path.endsWith("/state.json") || path.endsWith("/stock.json")) LIVE else FRESH)) refresh(path)
            return json(f.readBytes())
        }
        val b = fetch(path) ?: if (f.exists()) f.readBytes() else return null
        return json(b)
    }

    private fun json(b: ByteArray) = WebResourceResponse("application/json", "utf-8", 200, "OK", mapOf("Cache-Control" to "no-store"), ByteArrayInputStream(b))

    fun refresh(path: String) {
        if (busy.putIfAbsent(path, true) != null) return
        pool.execute { try { fetch(path) } finally { busy.remove(path) } }
    }

    /** 开应用时先把几份常用的读新，第一页就不必等。 */
    fun warm() = listOf("catalog", "profiles", "state", "stock", "agents").forEach { refresh("data/$it.json") }

    private fun fetch(path: String): ByteArray? = runCatching {
        val f = box(path)
        val tag = File(f.path + ".tag")
        val c = URL(server() + "/" + path).openConnection() as HttpURLConnection
        c.connectTimeout = WAIT
        c.readTimeout = WAIT * 2
        c.instanceFollowRedirects = false
        if (f.exists() && tag.exists()) c.setRequestProperty("If-None-Match", tag.readText())
        try {
            when (c.responseCode) {
                304 -> { f.setLastModified(System.currentTimeMillis()); f.readBytes() }
                200 -> {
                    val b = c.inputStream.use { it.readBytes() }
                    val t = File(f.path + ".new" + Thread.currentThread().id)
                    t.writeBytes(b)
                    t.renameTo(f)
                    val e = c.getHeaderField("ETag")
                    if (e != null) tag.writeText(e) else tag.delete()
                    b
                }
                else -> null
            }
        } finally { c.disconnect() }
    }.getOrNull()
}
