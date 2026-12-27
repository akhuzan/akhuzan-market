package xyz.akhuzanmarket.app

import android.annotation.SuppressLint
import android.net.Uri
import android.view.View
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient

/** 一份网页：一个内核，加上这一份自己的几样状态。一屏（Page）平时有一份；重读时背后另有一份，画好了才换上来。 */
class Leaf(val act: MainActivity) {
    lateinit var page: Page
    val web = WebView(act)
    @Volatile var url = ""
    /** 换上来之后要滚到的地方。 */
    @Volatile var y = 0
    var holds = false
    var keeps = false
    var menu = false
    var isReady = false
        private set
    var dead = false
        private set
    private val waiting = ArrayList<() -> Unit>()

    /** 正露着、由人在用的那一份：只有它说的话算数。 */
    val live get() = !dead && page.leaf === this

    init { setup() }

    @SuppressLint("SetJavaScriptEnabled")
    private fun setup() {
        web.setBackgroundColor(act.getColor(R.color.bg))
        web.isVerticalScrollBarEnabled = false
        web.isHorizontalScrollBarEnabled = false
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            setSupportMultipleWindows(false)
            setSupportZoom(false)
            // 字号跟手机的设置走，放得太大时收住，免得排版散开
            textZoom = (act.resources.configuration.fontScale.coerceIn(0.9f, 1.3f) * 100).toInt()
            userAgentString = "$userAgentString AkhuzanApp/${BuildConfig.VERSION_NAME}"
        }
        web.addJavascriptInterface(Bridge(this), "AkhuzanApp")
        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean {
                if (!r.isForMainFrame || !live) return false
                return act.stage.follow(r.url, page, r.hasGesture())
            }
            override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? = Site.answer(r)
            override fun doUpdateVisitedHistory(v: WebView, u: String, isReload: Boolean) { url = u }
            override fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean { if (!dead) page.lost(this@Leaf); return true }
            @SuppressLint("WebViewClientOnReceivedSslError")
            override fun onReceivedSslError(v: WebView, h: android.webkit.SslErrorHandler, e: android.net.http.SslError) {
                if (BuildConfig.DEBUG) h.proceed() else h.cancel()
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(v: WebView, cb: ValueCallback<Array<Uri>>, p: FileChooserParams) = act.choose(cb, p)
        }
    }

    /** 看不见的那几份要让内核也知道自己看不见，它才停下轮询与动画。 */
    fun show(on: Boolean) {
        if (dead) return
        web.visibility = if (on) View.VISIBLE else View.INVISIBLE
        if (on) web.onResume() else web.onPause()
    }

    /** 页面说内容齐了。 */
    fun ready() {
        if (isReady) return
        isReady = true
        waiting.toList().forEach { it() }
        waiting.clear()
    }

    /** 画好了就做，至多等 [ms] 毫秒。 */
    fun whenReady(ms: Long, f: () -> Unit) {
        if (isReady) return f()
        var done = false
        val once = { if (!done) { done = true; f() } }
        waiting.add(once)
        web.postDelayed(once, ms)
    }

    /** 等内核把眼下这一帧真的画出来，至多等 [ms] 毫秒。 */
    fun whenDrawn(ms: Long, f: () -> Unit) {
        if (dead) return f()
        var done = false
        val once = { if (!done) { done = true; f() } }
        web.postVisualStateCallback(1, object : WebView.VisualStateCallback() { override fun onComplete(id: Long) { web.postOnAnimation { once() } } })
        web.postDelayed(once, ms)
    }

    fun close() {
        if (dead) return
        dead = true
        web.stopLoading()
        web.removeJavascriptInterface("AkhuzanApp")
        web.destroy()
    }
}
