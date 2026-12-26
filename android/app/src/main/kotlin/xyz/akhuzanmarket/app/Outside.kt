package xyz.akhuzanmarket.app

import android.app.Activity
import android.content.Intent
import android.net.Uri
import org.json.JSONArray
import org.json.JSONObject

/** 离开本应用的几条路：Eravon、外部钱包、浏览器。 */
object Outside {
    const val ERAVON = "com.kaptonia.eravon.app"

    private fun has(act: Activity, pkg: String) = runCatching { act.packageManager.getPackageInfo(pkg, 0); true }.getOrDefault(false)
    private fun go(act: Activity, i: Intent) = runCatching { act.startActivity(i); true }.getOrDefault(false)

    fun hasEravon(act: Activity) = has(act, ERAVON)

    /** 只交给 Eravon 自己：别的应用登记了同一个地址头也接不到付款与签名的链接。 */
    fun eravon(act: Activity, link: String): Boolean {
        if (!link.startsWith("eravon:") || !hasEravon(act)) return false
        return go(act, Intent(Intent.ACTION_VIEW, Uri.parse(link)).setPackage(ERAVON).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** 能在自己的浏览器里打开一个网址的钱包。链接的写法照各家的开发文档。 */
    private class Wallet(val id: String, val name: String, val pkgs: List<String>, val link: (String) -> String)
    private val WALLETS = listOf(
        Wallet("metamask", "MetaMask", listOf("io.metamask")) { "https://link.metamask.io/dapp/" + it.removePrefix("https://") },
        Wallet("okx", "OKX Wallet", listOf("com.okx.wallet", "com.okinc.okex.gp")) { "okx://wallet/dapp/url?dappUrl=" + Uri.encode(it) },
        Wallet("trust", "Trust Wallet", listOf("com.wallet.crypto.trustapp")) { "trust://open_url?coin_id=60&url=" + Uri.encode(it) },
        Wallet("tp", "TokenPocket", listOf("vip.mytokenpocket")) { "tpdapp://open?params=" + Uri.encode(JSONObject().put("url", it).put("chain", "ETH").put("source", "Akhuzan Market").toString()) },
        Wallet("base", "Base", listOf("org.toshi")) { "https://go.cb-w.com/dapp?cb_url=" + Uri.encode(it) },
    )

    fun wallets(act: Activity): String {
        val a = JSONArray()
        for (w in WALLETS) if (w.pkgs.any { has(act, it) }) a.put(JSONObject().put("id", w.id).put("name", w.name))
        return a.toString()
    }

    fun wallet(act: Activity, id: String, url: String): Boolean {
        val w = WALLETS.find { it.id == id } ?: return false
        val pkg = w.pkgs.find { has(act, it) } ?: return false
        if (!Site.ours(Uri.parse(url))) return false
        return go(act, Intent(Intent.ACTION_VIEW, Uri.parse(w.link(url))).setPackage(pkg).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    /** 外站：系统浏览器。只放行网址、邮件与 Telegram。 */
    fun open(act: Activity, url: String): Boolean {
        val u = Uri.parse(url)
        if (u.scheme == "eravon") return eravon(act, url)
        if (u.scheme !in setOf("https", "http", "mailto", "tg")) return false
        return go(act, Intent(Intent.ACTION_VIEW, u).addCategory(Intent.CATEGORY_BROWSABLE).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }
}
