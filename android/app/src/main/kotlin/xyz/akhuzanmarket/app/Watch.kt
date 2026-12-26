package xyz.akhuzanmarket.app

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * 通知：不经谷歌的推送，由系统每隔一刻钟左右叫醒一次，凭这台设备自己的号去取还没看过的提醒。
 * 设备号只能取提醒，登录不了账号。提醒只有一句话与要打开的页，没有消息内容、金额与地址。
 */
object Watch {
    private const val JOB = 7
    private const val CHANNEL = "market"

    fun device(): String? = App.prefs.getString("device", null)

    fun state(ctx: Context): String {
        val m = ctx.getSystemService(NotificationManager::class.java)
        val off = m.getNotificationChannel(CHANNEL)?.importance == NotificationManager.IMPORTANCE_NONE
        return JSONObject().put("allowed", m.areNotificationsEnabled() && !off).put("asked", App.prefs.getBoolean("asked", false)).put("device", device() ?: JSONObject.NULL).toString()
    }

    fun on(ctx: Context, device: String) {
        App.prefs.edit().putString("device", device).putLong("seen", 0).apply()
        plan(ctx)
    }

    fun off(ctx: Context) {
        App.prefs.edit().remove("device").apply()
        ctx.getSystemService(JobScheduler::class.java).cancel(JOB)
    }

    fun plan(ctx: Context) {
        channel(ctx)
        if (device() == null) return
        val s = ctx.getSystemService(JobScheduler::class.java)
        if (s.getPendingJob(JOB) != null) return
        s.schedule(JobInfo.Builder(JOB, ComponentName(ctx, WatchJob::class.java)).setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).setPeriodic(15 * 60_000L).setPersisted(true).build())
    }

    fun channel(ctx: Context) = ctx.getSystemService(NotificationManager::class.java)
        .createNotificationChannel(NotificationChannel(CHANNEL, App.w("channel"), NotificationManager.IMPORTANCE_DEFAULT))

    /** 问一次。交回要不要再试。 */
    fun look(ctx: Context): Boolean {
        val dev = device() ?: return false
        val seen = App.prefs.getLong("seen", 0)
        val c = URL(Site.server() + "/api/app/notes").openConnection() as HttpURLConnection
        try {
            c.requestMethod = "POST"
            c.connectTimeout = 15_000
            c.readTimeout = 20_000
            c.doOutput = true
            c.setRequestProperty("Content-Type", "application/json")
            c.outputStream.use { it.write(JSONObject().put("device", dev).put("seen", seen).toString().toByteArray()) }
            if (c.responseCode == 404) { off(ctx); return false }
            if (c.responseCode != 200) return true
            val l = JSONObject(c.inputStream.bufferedReader().readText()).getJSONArray("notes")
            var top = seen
            for (i in 0 until l.length()) { val n = l.getJSONObject(i); top = maxOf(top, n.getLong("id")); if (!App.front) show(ctx, n) }
            if (top > seen) App.prefs.edit().putLong("seen", top).apply()
            return false
        } catch (e: Exception) { return true } finally { c.disconnect() }
    }

    private fun show(ctx: Context, n: JSONObject) {
        val id = n.getLong("id").toInt()
        val open = Intent(Intent.ACTION_VIEW, Uri.parse(Site.ORIGIN + n.getString("url")), ctx, MainActivity::class.java)
        val b = Notification.Builder(ctx, CHANNEL).setSmallIcon(R.drawable.ic_note).setColor(ctx.getColor(R.color.accent_ink))
            .setContentTitle(n.getString("title")).setContentText(n.getString("body")).setAutoCancel(true)
            .setContentIntent(PendingIntent.getActivity(ctx, id, open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE))
        ctx.getSystemService(NotificationManager::class.java).notify(n.optString("kind"), id, b.build())
    }
}

class WatchJob : JobService() {
    override fun onStartJob(p: JobParameters): Boolean {
        Thread { val again = Watch.look(applicationContext); jobFinished(p, again) }.start()
        return true
    }
    override fun onStopJob(p: JobParameters) = true
}
