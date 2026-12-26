package xyz.akhuzanmarket.app

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.database.MatrixCursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.util.Base64
import java.io.File
import java.io.FileNotFoundException

object Files {
    /** 存进手机的「下载」。交回它的地址，存不成交回空串。 */
    fun save(ctx: Context, name: String, mime: String, b64: String): String = runCatching {
        val clean = name.replace(Regex("""[\\/:*?"<>|\u0000-\u001f]"""), "-").take(120)
        val r = ctx.contentResolver
        val v = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, clean)
            put(MediaStore.Downloads.MIME_TYPE, mime)
            put(MediaStore.Downloads.IS_PENDING, 1)
        }
        val u = r.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v)!!
        r.openOutputStream(u)!!.use { it.write(Base64.decode(b64, Base64.DEFAULT)) }
        r.update(u, ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }, null, null)
        u.toString()
    }.getOrDefault("")

    fun send(act: Activity, uri: String, mime: String) {
        val u = Uri.parse(uri)
        val i = Intent(Intent.ACTION_SEND).setType(mime).putExtra(Intent.EXTRA_STREAM, u).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        i.clipData = ClipData.newRawUri(null, u)
        runCatching { act.startActivity(Intent.createChooser(i, null)) }
    }

    fun shareText(act: Activity, text: String) {
        runCatching { act.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null)) }
    }

    fun copy(act: Activity, text: String) = act.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(null, text))

    /** 只在人点「粘贴」时读剪贴板。 */
    fun paste(act: Activity): String = runCatching {
        act.getSystemService(ClipboardManager::class.java).primaryClip?.getItemAt(0)?.coerceToText(act)?.toString().orEmpty().take(4000)
    }.getOrDefault("")

    fun shot(ctx: Context): Pair<File, Uri> {
        val d = File(ctx.cacheDir, "shots").apply { mkdirs() }
        d.listFiles()?.filter { System.currentTimeMillis() - it.lastModified() > 86_400_000 }?.forEach { it.delete() }
        val f = File(d, "${System.currentTimeMillis()}.jpg")
        return f to Uri.parse("content://${ctx.packageName}.shots/${f.name}")
    }
}

/** 相机把照片写进来的地方：只认自己那一个目录里的文件名，不对别的应用公开，靠一次性授权。 */
class Shots : ContentProvider() {
    private fun file(u: Uri): File {
        val n = u.lastPathSegment ?: throw FileNotFoundException()
        if (!Regex("""\d{1,20}\.jpg""").matches(n)) throw FileNotFoundException()
        return File(File(context!!.cacheDir, "shots"), n)
    }

    override fun onCreate() = true
    override fun getType(u: Uri) = "image/jpeg"
    override fun openFile(u: Uri, mode: String): ParcelFileDescriptor {
        val f = file(u)
        f.parentFile!!.mkdirs()
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.parseMode(mode))
    }
    override fun query(u: Uri, p: Array<String>?, s: String?, a: Array<String>?, o: String?): Cursor {
        val f = file(u)
        val cols = p ?: arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
        return MatrixCursor(cols).apply { addRow(cols.map { if (it == OpenableColumns.SIZE) f.length() else if (it == OpenableColumns.DISPLAY_NAME) f.name else null }) }
    }
    override fun insert(u: Uri, v: ContentValues?) = null
    override fun update(u: Uri, v: ContentValues?, s: String?, a: Array<String>?) = 0
    override fun delete(u: Uri, s: String?, a: Array<String>?) = 0
}
