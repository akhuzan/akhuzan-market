package xyz.akhuzanmarket.app

import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.os.storage.StorageManager
import android.provider.Settings
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap

/**
 * 装 Eravon，装本应用的新版。安装包断了能接着下，下完核对 SHA-256，对上了才交给系统的安装界面，由人确认。
 * 状态：none 没有 · get 下载中 · bad 校验不符 · net 连不上 · space 空间不够 · ok 下好了 · allow 要先允许本应用安装 · ask 等人确认 · done 装好了 · no 没装上 · fit 这台手机装不了
 */
object Apk {
    const val ACTION = "xyz.akhuzanmarket.app.INSTALLED"
    private const val ID = "id"

    private class Job(val url: String, val sha: String, val size: Long) {
        @Volatile var state = "get"
        @Volatile var got = 0L
        @Volatile var stop = false
    }

    private val jobs = ConcurrentHashMap<String, Job>()
    @Volatile private var allowing: String? = null

    private fun file(id: String): File = File(File(App.it.cacheDir, "apk").apply { mkdirs() }, "$id.apk")

    fun state(id: String): String {
        val o = JSONObject().put("allowed", App.it.packageManager.canRequestPackageInstalls())
        // Eravon 只有 64 位 ARM 的安装包：别的手机在下载之前就说明
        if (id == "eravon" && "arm64-v8a" !in Build.SUPPORTED_ABIS) return o.put("s", "fit").toString()
        val j = jobs[id] ?: return o.put("s", "none").toString()
        return o.put("s", j.state).put("got", j.got).put("size", j.size).toString()
    }

    fun stop(id: String) { jobs[id]?.let { it.stop = true; it.state = "none" } }

    /** 还能用多少字节，系统能腾出来的缓存也算上。 */
    private fun room(): Long = runCatching { App.it.getSystemService(StorageManager::class.java).let { it.getAllocatableBytes(it.getUuidForPath(App.it.cacheDir)) } }.getOrElse { App.it.cacheDir.usableSpace }

    /** 打开系统里「允许安装应用」的那一页。下载不停；允许之后回来，下好了的接着装。 */
    fun allow(act: MainActivity, id: String, link: String) {
        allowing = id
        App.prefs.edit().putString("wait", JSONObject().put("link", link).put("at", System.currentTimeMillis()).put("id", id).apply { jobs[id]?.let { put("url", it.url).put("sha", it.sha).put("size", it.size) } }.toString()).commit()
        runCatching { act.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${act.packageName}"))) }
    }

    /** 有的系统在人打开「允许安装」时会把本应用关掉。重开之后接着下、接着装，把当时那一条链接交回来，只交一次。 */
    @Synchronized fun waited(act: MainActivity): String {
        if (allowing != null || jobs.isNotEmpty()) return ""
        // 新版已经装上的、或上回没装成的，安装包不留
        val o = JSONObject(App.prefs.getString("wait", null) ?: return "".also { file("self").delete() })
        App.prefs.edit().remove("wait").apply()
        if (!o.has("url") || System.currentTimeMillis() - o.getLong("at") > 30 * 60_000 || o.getString("id") == "eravon" && Outside.hasEravon(act)) return ""
        start(act, o.getString("id"), o.getString("url"), o.getString("sha"), o.getLong("size"))
        return o.toString()
    }

    fun start(act: MainActivity, id: String, url: String, sha: String, size: Long) {
        if (!Regex("[a-z]{1,20}").matches(id) || !Regex("[0-9a-f]{64}").matches(sha) || (Uri.parse(url).scheme != "https" && !BuildConfig.DEBUG)) return
        val was = jobs[id]
        if (was != null && was.sha == sha && was.state in setOf("get", "ask")) return
        if (was != null && was.sha == sha && was.state in setOf("ok", "allow", "no")) return hand(act, id, was)
        val j = Job(url, sha, size)
        jobs[id] = j
        Thread({ run(act, id, j) }, "apk-$id").start()
    }

    private fun hash(f: File): String {
        val d = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { s -> val b = ByteArray(1 shl 16); while (true) { val n = s.read(b); if (n < 0) break; d.update(b, 0, n) } }
        return d.digest().joinToString("") { "%02x".format(it) }
    }

    private fun run(act: MainActivity, id: String, j: Job) {
        val f = file(id)
        val part = File(f.path + "." + j.sha.take(12))
        f.parentFile!!.listFiles()?.filter { it.name.startsWith("$id.apk") && it != f && it != part }?.forEach { it.delete() }
        if (!(f.exists() && f.length() > 0 && hash(f) == j.sha)) {
            f.delete()
            // 下载一份，交给系统时再写一份
            if (room() < j.size * 2 - part.length()) { j.state = "space"; return }
            var tries = 0
            while (!j.stop) {
                val before = part.length()
                val whole = runCatching { pull(j, part) }.getOrElse { false }
                if (j.stop) return
                if (whole) break
                if (room() < 4L shl 20) { j.state = "space"; return }
                if (part.length() > before) tries = 0
                if (++tries > 4) { j.state = "net"; return }
                Thread.sleep(1200L * tries)
            }
            if (j.stop) return
            if (hash(part) != j.sha) { part.delete(); j.state = "bad"; return }
            part.renameTo(f)
        }
        j.got = f.length()
        j.state = "ok"
        act.runOnUiThread { if (!act.isDestroyed) hand(act, id, j) }
    }

    /** 从断开的地方接着下。交回真是整个下完了。 */
    private fun pull(j: Job, part: File): Boolean {
        var at = j.url
        for (hop in 0..5) {
            val c = URL(at).openConnection() as HttpURLConnection
            c.connectTimeout = 15_000
            c.readTimeout = 30_000
            c.instanceFollowRedirects = false
            val have = part.length()
            if (have > 0) c.setRequestProperty("Range", "bytes=$have-")
            try {
                val code = c.responseCode
                if (code in 300..399) {
                    val to = URL(URL(at), c.getHeaderField("Location") ?: throw IOException("redirect"))
                    if (to.protocol != "https" && !BuildConfig.DEBUG) throw IOException("not https")
                    at = to.toString()
                    continue
                }
                if (code == 416) return true
                if (code != 200 && code != 206) throw IOException("HTTP $code")
                val add = code == 206
                j.got = if (add) have else 0
                FileOutputStream(part, add).use { out ->
                    c.inputStream.use { s ->
                        val b = ByteArray(1 shl 16)
                        while (!j.stop) { val n = s.read(b); if (n < 0) return true; out.write(b, 0, n); j.got += n }
                    }
                }
                return false
            } finally { c.disconnect() }
        }
        throw IOException("too many redirects")
    }

    private fun hand(act: MainActivity, id: String, j: Job) {
        if (!act.packageManager.canRequestPackageInstalls()) {
            j.state = "allow"
            return
        }
        j.state = "ask"
        Thread({
            runCatching {
                val f = file(id)
                val pi = act.packageManager.packageInstaller
                val p = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
                if (id == "self") p.setAppPackageName(act.packageName) else if (id == "eravon") p.setAppPackageName(Outside.ERAVON)
                if (Build.VERSION.SDK_INT >= 31) p.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_REQUIRED)
                val n = pi.createSession(p)
                pi.openSession(n).use { s ->
                    s.openWrite("base.apk", 0, f.length()).use { out -> f.inputStream().use { it.copyTo(out) }; s.fsync(out) }
                    val back = Intent(act, MainActivity::class.java).setAction(ACTION).putExtra(ID, id).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                    val flags = PendingIntent.FLAG_UPDATE_CURRENT or (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
                    s.commit(PendingIntent.getActivity(act, n, back, flags).intentSender)
                }
            }.onFailure { j.state = "no" }
        }, "install-$id").start()
    }

    /** 从「允许安装」的设置页回来：允许了就接着装。 */
    fun back(act: MainActivity) {
        val id = allowing ?: return
        allowing = null
        App.prefs.edit().remove("wait").apply()
        val j = jobs[id] ?: return
        if (j.state == "allow" && act.packageManager.canRequestPackageInstalls()) hand(act, id, j)
    }

    fun landed(act: MainActivity, i: Intent): Boolean {
        if (i.action != ACTION) return false
        val id = i.getStringExtra(ID) ?: return true
        when (i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val ask = if (Build.VERSION.SDK_INT >= 33) i.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) else @Suppress("DEPRECATION") i.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
                if (ask != null) runCatching { act.startActivity(ask) }
            }
            PackageInstaller.STATUS_SUCCESS -> { jobs[id]?.state = "done"; file(id).delete(); act.stage.tell("installed", JSONObject().put("id", id)) }
            PackageInstaller.STATUS_FAILURE_STORAGE -> jobs[id]?.state = "space"
            PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> jobs[id]?.state = "fit"
            else -> jobs[id]?.state = "no"
        }
        return true
    }
}
