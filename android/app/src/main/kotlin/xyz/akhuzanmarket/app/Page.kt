package xyz.akhuzanmarket.app

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.net.Uri
import android.view.HapticFeedbackConstants
import android.view.ViewGroup
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import org.json.JSONObject

/**
 * 一屏：露着的一份网页，加外壳要记的几样。页签各有一屏常驻，点进去的每一页另开一屏叠在上面，回来时还在原处。
 * 重读从不当着人的面：新的一份在背后读好、画好，再换上来。
 */
@SuppressLint("ViewConstructor")
class Page(val act: MainActivity, val tab: String?, val side: String? = null) : FrameLayout(act) {
    var leaf: Leaf? = null
        private set
    /** 背后正在读的一份；换上来或作废时做 [after]。 */
    private var next: Leaf? = null
    private var after: (() -> Unit)? = null
    /** 同一页的另一半（订单与包裹）：换下来的留着，再点就是现成的。 */
    private var half: Leaf? = null
    private var coming: Leaf? = null
    private var want = ""

    val url get() = leaf?.url ?: want
    val holds get() = leaf?.holds == true
    val keeps get() = leaf?.keeps == true
    /** 浮着一样东西（切换的菜单、客服小窗）：返回键先收它，底栏照常能点。 */
    val menu get() = leaf?.menu == true
    val isReady get() = leaf?.isReady == true
    var gone = false
        private set
    var stale = false
    private var shown = false

    init {
        setBackgroundColor(act.getColor(R.color.bg))
        isClickable = true
    }

    private fun build(u: String, y: Int): Leaf = act.stage.leaf().also { l ->
        l.page = this
        l.url = u
        l.y = y
        // 放在最底下：露着的那一份盖着它
        addView(l.web, 0, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        l.show(shown)
        l.web.loadUrl(u)
    }

    private fun drop(l: Leaf?) {
        if (l == null) return
        removeView(l.web)
        l.close()
    }

    fun load(u: String) {
        want = u
        stale = false
        cancel()
        drop(leaf)
        leaf = build(u, 0)
        act.stage.held(this)
    }

    private fun cancel() {
        drop(next); next = null
        drop(coming); coming = null
        after?.let { after = null; it() }
    }

    /** 在背后重读，画好了换上来。[then] 不论成没成都会叫到。 */
    fun renew(u: String = url, y: Int = 0, then: (() -> Unit)? = null) {
        if (gone) { then?.invoke(); return }
        if (leaf == null) { load(u); then?.invoke(); return }
        stale = false
        cancel()
        val l = build(u, y)
        next = l
        after = then
        l.whenReady(7000) {
            val put = {
                if (next === l && !gone) {
                    val old = leaf
                    next = null
                    leaf = l
                    drop(old)
                    drop(half); half = null
                    act.stage.held(this)
                    act.syncBack()
                    after?.let { after = null; it() }
                }
            }
            // 收掉旧内核要占一下主线程，等手上的动画走完
            val go = { act.stage.calm { put() } }
            if (next === l) { if (shown) l.whenDrawn(150, go) else go() }
        }
    }

    /** 滚到哪里记着，再重读。 */
    fun again(then: (() -> Unit)? = null) = js("Math.round(window.scrollY)") { renew(url, it.toDoubleOrNull()?.toInt() ?: 0, then) }

    /** 换到另一半：读好才动，新的顺着方向轻轻推上来，盖住旧的。 */
    fun flip(u: String) {
        val old = leaf ?: return load(u)
        val name = Uri.parse(u).lastPathSegment
        if (coming != null) return
        cancel()
        val l = half?.takeIf { Uri.parse(it.url).lastPathSegment == name && it.isReady } ?: build(u, 0).also { drop(half); half = null }
        coming = l
        l.show(shown)
        l.whenReady(1500) { l.whenDrawn(90) {
            if (coming !== l || gone) return@whenDrawn
            coming = null
            if (!l.isReady) l.web.evaluateJavascript("window.AMApp && AMApp.on('late')", null)
            leaf = l
            half = old
            l.web.bringToFront()
            act.stage.held(this)
            act.syncBack()
            val far = 34 * resources.displayMetrics.density * (if (name.orEmpty().contains("parcels")) 1 else -1) * (if (App.rtl) -1 else 1)
            ValueAnimator.ofFloat(0f, 1f).apply {
                duration = 190
                interpolator = PathInterpolator(.22f, .9f, .24f, 1f)
                addUpdateListener { val f = it.animatedValue as Float; l.web.translationX = far * (1 - f); l.web.alpha = (f * 1.6f).coerceAtMost(1f) }
                addListener(object : AnimatorListenerAdapter() { override fun onAnimationEnd(x: Animator) { l.web.translationX = 0f; l.web.alpha = 1f; if (half === old) old.show(false) } })
                start()
            }
        } }
    }

    fun dropHalf() { drop(half); half = null }

    /** 内核被系统收走了：露着的那一份重开，别的作废。 */
    fun lost(l: Leaf) {
        when {
            l === leaf -> { val u = url; leaf = null; drop(l); if (!gone && u.isNotEmpty()) load(u) }
            l === next || l === coming -> cancel()
            l === half -> dropHalf()
            else -> l.close()
        }
    }

    /** 画好了就做，至多等 [ms] 毫秒。 */
    fun whenReady(ms: Long, f: () -> Unit) { val l = leaf; if (l == null) f() else l.whenReady(ms, f) }
    /** 刚从看不见变成看得见：等内核把这一帧画出来。 */
    fun whenDrawn(ms: Long, f: () -> Unit) { val l = leaf; if (l == null) f() else l.whenDrawn(ms, f) }
    /** 还没画好就得上场：页面先垫着灰底，齐了再淡入。 */
    fun late() { if (!isReady) tell("late") }

    fun show(on: Boolean) {
        visibility = if (on) VISIBLE else INVISIBLE
        if (shown == on) return
        shown = on
        leaf?.show(on)
        next?.show(on)
        if (on && stale) again()
    }

    fun js(code: String, then: ((String) -> Unit)? = null) { leaf?.web?.evaluateJavascript(code, then) ?: then?.invoke("null") }

    fun keyboard(n: Int) {
        val w = leaf?.web ?: return
        if (n > 12) return
        if (act.stage.top() !== this || !w.isShown || !w.hasWindowFocus()) { w.postDelayed({ keyboard(n + 1) }, 100); return }
        w.requestFocus()
        w.postDelayed({ if (act.stage.top() === this) act.getSystemService(android.view.inputmethod.InputMethodManager::class.java).showSoftInput(w, 0) }, 120)
    }

    fun tell(name: String, data: JSONObject = JSONObject()) = js("window.AMApp && AMApp.on(${JSONObject.quote(name)}, $data)")
    fun tick() { performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK) }

    fun theme() {
        setBackgroundColor(act.getColor(R.color.bg))
        for (l in listOfNotNull(leaf, next, half, coming)) l.web.setBackgroundColor(act.getColor(R.color.bg))
    }

    fun close() {
        gone = true
        cancel()
        dropHalf()
        drop(leaf)
        leaf = null
    }
}
