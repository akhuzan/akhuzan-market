package xyz.akhuzanmarket.app

import android.app.Application
import android.content.Context
import android.content.SharedPreferences
import org.json.JSONObject
import java.util.Locale

/** 本机记的几样：语言、身份、通知的设备号。钥与口令一概没有。 */
class App : Application() {
    override fun onCreate() {
        super.onCreate()
        it = this
        prefs = getSharedPreferences("app", Context.MODE_PRIVATE)
        words = JSONObject(assets.open("words.json").bufferedReader().readText())
    }

    companion object {
        lateinit var it: App
        lateinit var prefs: SharedPreferences
        private lateinit var words: JSONObject

        val LANGS = listOf("zh", "en", "es", "ar", "fr", "id")

        /** 界面语言：人选过的，否则手机的语言，再否则英文。 */
        var lang: String
            get() = prefs.getString("lang", null) ?: guess()
            set(v) = prefs.edit().putString("lang", v).apply()

        private fun guess(): String {
            val l = Locale.getDefault().language.let { if (it == "in") "id" else it }
            return if (l in LANGS) l else "en"
        }

        /** 三边：买家、卖家、推广，各有自己的页签。 */
        val ROLES = listOf("buyer", "seller", "promote")
        var role: String
            get() = prefs.getString("role", "buyer")!!
            set(v) = prefs.edit().putString("role", v).apply()

        fun w(key: String): String = words.getJSONObject(lang).optString(key).ifEmpty { words.getJSONObject("en").getString(key) }

        val rtl get() = lang == "ar"

        /** 人正看着应用：这时不弹通知，页面自己会更新。 */
        @Volatile var front = false
    }
}
