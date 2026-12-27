package xyz.akhuzanmarket.app

import android.webkit.JavascriptInterface

/** 页面脚本能向外壳要的事。只有本站自己的页面在这个内核里打开，外站一律交给系统浏览器。 */
class Bridge(private val leaf: Leaf) {
    private val act get() = leaf.act
    private val page get() = leaf.page
    private fun any(f: () -> Unit) = act.runOnUiThread { if (!leaf.dead && !page.gone) f() }
    private fun ui(f: () -> Unit) = any { if (leaf.live) f() }

    @JavascriptInterface fun version() = BuildConfig.VERSION_NAME
    @JavascriptInterface fun code() = BuildConfig.VERSION_CODE
    @JavascriptInterface fun insets() = act.insetsJson()
    @JavascriptInterface fun role() = page.side ?: App.role
    @JavascriptInterface fun isTab() = page.tab != null
    @JavascriptInterface fun first() = !App.prefs.getBoolean("met", false)

    /** 第一屏画好了：可以滑进来了。 */
    @JavascriptInterface fun ready() = any { leaf.ready() }
    /** 整页重读：在背后读好一份新的再换上，滚到 [y]。 */
    @JavascriptInterface fun again(y: Int) = ui { page.renew(page.url, y) }
    @JavascriptInterface fun spot(): Int = leaf.y
    @JavascriptInterface fun open(url: String) = ui { act.stage.open(url, page, tapped = true) }
    @JavascriptInterface fun replace(url: String) = ui { act.stage.replace(url, page) }
    /** 光标已经放进框里：等这一屏滑进来，把键盘也叫出来。网页自己放光标叫不出键盘。 */
    @JavascriptInterface fun keyboard() = ui { page.keyboard(0) }
    @JavascriptInterface fun back() = ui { act.back() }
    /** 有弹层、或表单走到第几步：返回键先交给页面。 */
    @JavascriptInterface fun hold(on: Boolean) = any { leaf.holds = on; if (leaf.live) { act.stage.held(page); act.syncBack() } }
    @JavascriptInterface fun menu(on: Boolean) = any { leaf.menu = on; if (leaf.live) act.syncBack() }
    /** 表单里填了东西：别的页有变动时不重载它。 */
    @JavascriptInterface fun keep(on: Boolean) = any { leaf.keeps = on }
    /** 账号、订单、消息有了变动：垫在下面的页趁看不见的时候重读。 */
    @JavascriptInterface fun changed() = ui { act.stage.changed(page) }
    @JavascriptInterface fun badge(buyer: Int, seller: Int) = ui { act.stage.badge(buyer, seller) }
    @JavascriptInterface fun role(r: String) = ui { act.stage.role(r) }
    @JavascriptInterface fun met(r: String) = ui { act.stage.met(r) }
    @JavascriptInterface fun language(l: String) = ui { act.stage.language(l) }
    @JavascriptInterface fun fresh() { Site.strict = System.currentTimeMillis() }
    @JavascriptInterface fun tick() = ui { page.tick() }

    // ---- Eravon 与钱包
    @JavascriptInterface fun hasEravon() = Outside.hasEravon(act)
    @JavascriptInterface fun eravon(link: String): Boolean = Outside.eravon(act, link)
    @JavascriptInterface fun wallets(): String = Outside.wallets(act)
    @JavascriptInterface fun wallet(id: String, url: String): Boolean = Outside.wallet(act, id, url)
    @JavascriptInterface fun outside(url: String) = ui { Outside.open(act, url) }

    // ---- 装 Eravon、装本应用的新版：下载、核对校验和、交给系统的安装界面
    @JavascriptInterface fun install(id: String, url: String, sha: String, size: String) = Apk.start(act, id, url, sha, size.toLongOrNull() ?: 0)
    @JavascriptInterface fun installState(id: String): String = Apk.state(id)
    @JavascriptInterface fun installAllow(id: String, link: String) = ui { Apk.allow(act, id, link) }
    @JavascriptInterface fun installWaited(): String = Apk.waited(act)
    @JavascriptInterface fun installStop(id: String) = Apk.stop(id)

    // ---- 文件与分享
    @JavascriptInterface fun save(name: String, mime: String, b64: String): String = Files.save(act, name, mime, b64)
    @JavascriptInterface fun send(uri: String, mime: String) = ui { Files.send(act, uri, mime) }
    @JavascriptInterface fun share(text: String) = ui { Files.shareText(act, text) }
    @JavascriptInterface fun copy(text: String) = ui { Files.copy(act, text) }
    @JavascriptInterface fun paste(): String = Files.paste(act)
    @JavascriptInterface fun shared(): String = act.takeShared()

    // ---- 通知
    @JavascriptInterface fun notifyState(): String = Watch.state(act)
    @JavascriptInterface fun notifyAsk() = ui { act.askNotify() }
    @JavascriptInterface fun notifyOn(device: String) = Watch.on(act, device)
    @JavascriptInterface fun notifyOff() = Watch.off(act)
}
