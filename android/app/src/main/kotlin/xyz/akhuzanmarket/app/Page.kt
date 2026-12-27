package xyz.akhuzanmarket.app

import android.annotation.SuppressLint
import android.net.Uri
import android.view.HapticFeedbackConstants
import android.view.ViewGroup
import android.webkit.RenderProcessGoneDetail
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import org.json.JSONObject

/** 一屏：一个网页内核加外壳要记的几样。页签各有一屏常驻，点进去的每一页另开一屏叠在上面，回来时还在原处。 */
@SuppressLint("ViewConstructor")
class Page(val act: MainActivity, val tab: String?, val side: String? = null) : FrameLayout(act) {
    private var web: WebView? = null
    var url = ""
        private set
    var holds = false
    var keeps = false
    /** 标题旁的切换开着：返回键先收它，底栏照常能点。 */
    var menu = false
    var gone = false
        private set
    var stale = false
    private var shown = false
    private var onReady: (() -> Unit)? = null
    var isReady = false
        private set

    init {
        setBackgroundColor(act.getColor(R.color.bg))
        isClickable = true
    }

    private fun make(): WebView = WebView(act).also { w ->
        web = w
        addView(w, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        setup(w)
        // 看不见的那几屏要让内核也知道自己看不见，它才停下轮询与动画
        if (!shown) { w.visibility = INVISIBLE; w.onPause() }
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun setup(w: WebView) {
        w.setBackgroundColor(act.getColor(R.color.bg))
        w.isVerticalScrollBarEnabled = false
        w.isHorizontalScrollBarEnabled = false
        w.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            setSupportMultipleWindows(false)
            setSupportZoom(false)
            // 字号跟手机的设置走，放得太大时收住，免得排版散开
            textZoom = (resources.configuration.fontScale.coerceIn(0.9f, 1.3f) * 100).toInt()
            userAgentString = "$userAgentString AkhuzanApp/${BuildConfig.VERSION_NAME}"
        }
        w.addJavascriptInterface(Bridge(this), "AkhuzanApp")
        w.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean {
                if (!r.isForMainFrame) return false
                return act.stage.follow(r.url, this@Page, r.hasGesture())
            }
            override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? = Site.answer(r)
            override fun doUpdateVisitedHistory(v: WebView, u: String, isReload: Boolean) { url = u }
            override fun onPageCommitVisible(v: WebView, u: String) { postDelayed({ ready() }, 400) }
            override fun onRenderProcessGone(v: WebView, d: RenderProcessGoneDetail): Boolean { reborn(); return true }
            @SuppressLint("WebViewClientOnReceivedSslError")
            override fun onReceivedSslError(v: WebView, h: android.webkit.SslErrorHandler, e: android.net.http.SslError) {
                if (BuildConfig.DEBUG) h.proceed() else h.cancel()
            }
        }
        w.webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(v: WebView, cb: ValueCallback<Array<Uri>>, p: FileChooserParams) = act.choose(cb, p)
        }
    }

    fun load(u: String) {
        url = u
        isReady = false
        holds = false
        menu = false
        act.stage.held(this)
        keeps = false
        stale = false
        (web ?: make()).loadUrl(u)
    }

    /** 内核被系统收走了：重开一个，回到同一页。 */
    private fun reborn() {
        web?.let { removeView(it); it.destroy() }
        web = null
        if (!gone && url.isNotEmpty()) load(url)
    }

    /** 页面说内容齐了：等内核把这一帧真的画出来，再告诉等着滑的那一头。 */
    fun ready() {
        if (isReady) return
        isReady = true
        val w = web
        if (w == null || onReady == null) return
        w.postVisualStateCallback(1, object : WebView.VisualStateCallback() { override fun onComplete(id: Long) { w.postOnAnimation { onReady?.invoke() } } })
    }

    /** 画好了就做，至多等 [ms] 毫秒：滑入不等网络。 */
    fun whenReady(ms: Long, f: () -> Unit) {
        if (isReady) return f()
        var done = false
        val once = { if (!done) { done = true; onReady = null; f() } }
        onReady = once
        postDelayed(once, ms)
    }

    /** 刚从看不见变成看得见：等内核把这一帧画出来，至多等 [ms] 毫秒。 */
    fun whenDrawn(ms: Long, f: () -> Unit) {
        var done = false
        val once = { if (!done) { done = true; f() } }
        web?.postVisualStateCallback(2, object : WebView.VisualStateCallback() { override fun onComplete(id: Long) { postOnAnimation { once() } } })
        postDelayed(once, ms)
    }

    fun show(on: Boolean) {
        visibility = if (on) VISIBLE else INVISIBLE
        if (shown == on) return
        shown = on
        web?.let { it.visibility = if (on) VISIBLE else INVISIBLE; if (on) it.onResume() else it.onPause() }
        if (on && stale) reload()
    }

    fun reload() {
        stale = false
        js("window.AMApp ? AMApp.again() : location.reload()")
    }

    fun js(code: String, then: ((String) -> Unit)? = null) { web?.evaluateJavascript(code, then) ?: then?.invoke("null") }
    fun keyboard(n: Int) {
        val w = web ?: return
        if (n > 12) return
        if (act.stage.top() !== this || !w.isShown || !w.hasWindowFocus()) { w.postDelayed({ keyboard(n + 1) }, 100); return }
        w.requestFocus()
        w.postDelayed({ if (act.stage.top() === this) act.getSystemService(android.view.inputmethod.InputMethodManager::class.java).showSoftInput(w, 0) }, 120)
    }

    fun tell(name: String, data: JSONObject = JSONObject()) = js("window.AMApp && AMApp.on(${JSONObject.quote(name)}, $data)")
    fun tick() { performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK) }

    fun theme() {
        setBackgroundColor(act.getColor(R.color.bg))
        web?.setBackgroundColor(act.getColor(R.color.bg))
    }

    fun close() {
        gone = true
        web?.let { it.stopLoading(); removeView(it); it.removeJavascriptInterface("AkhuzanApp"); it.destroy() }
        web = null
    }
}
