package xyz.akhuzanmarket.app

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.net.Uri
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import org.json.JSONObject

/**
 * 整个舞台：最下面一排页签各有一屏，点进去的页从侧面滑进来叠在上面。
 * 一条网址往哪里去只在这里定：页签的页切过去，同一页的两半就地换，其余另开一屏，外站交给系统。
 */
@SuppressLint("ViewConstructor")
class Stage(private val act: MainActivity) : FrameLayout(act) {
    private val base = FrameLayout(act)
    private val tabs = FrameLayout(act)
    private val shade = View(act).apply { setBackgroundColor(0xFF000000.toInt()); alpha = 0f; visibility = GONE }
    val bar = TabBar(act) { tap(it) }
    private var pages = arrayOf<Page?>()
    private val stack = ArrayList<Page>()
    private val unread = intArrayOf(0, 0)
    private var moving: ValueAnimator? = null
    private var lastUrl = ""
    private var lastAt = 0L
    private var bottom = 0

    init {
        base.addView(tabs, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        base.addView(bar, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, android.view.Gravity.BOTTOM))
        addView(base, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        addView(shade, LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    }

    // ---- 页签

    private fun rows(role: String) = if (role == "seller") listOf(
        Tab("seller.html", R.drawable.ic_grid, App.w("items")), Tab("seller-agent.html", R.drawable.ic_link, App.w("agents")),
        Tab("seller-messages.html", R.drawable.ic_chat, App.w("messages"), true), Tab("seller-orders.html", R.drawable.ic_orders, App.w("orders")), Tab("seller-shop.html", R.drawable.ic_shop, App.w("shop")),
    ) else listOf(
        Tab("index.html", R.drawable.ic_home, App.w("home")), Tab("agents.html", R.drawable.ic_link, App.w("agents")),
        Tab("messages.html", R.drawable.ic_chat, App.w("messages"), true), Tab("orders.html", R.drawable.ic_orders, App.w("orders")), Tab("me.html", R.drawable.ic_me, App.w("me")),
    )
    private var set = rows(App.role)

    /** 重新摆一排：第一次打开、换身份、换语言都走这里。 */
    fun begin(at: Int = 0) {
        clear()
        removeCallbacks(ahead)
        layoutDirection = if (App.rtl) LAYOUT_DIRECTION_RTL else LAYOUT_DIRECTION_LTR
        set = rows(App.role)
        pages.forEach { it?.close() }
        tabs.removeAllViews()
        pages = arrayOfNulls(set.size)
        bar.set(set, at)
        paintBadge()
        select(at)
        settle()
        removeCallbacks(ahead)
        postDelayed(ahead, 1400)
    }

    /** 第一屏好了之后，趁闲着把其余页签一个个备好：点过去就是现成的。内存小的手机不备。 */
    private val ahead = object : Runnable {
        override fun run() {
            if (act.isDestroyed || !App.front || act.getSystemService(android.app.ActivityManager::class.java).let { it.isLowRamDevice || it.memoryClass < 192 }) return
            val i = pages.indices.firstOrNull { pages[it] == null } ?: return
            if (moving == null) Page(act, set[i].page).also { pages[i] = it; tabs.addView(it, 0, full()); it.visibility = INVISIBLE; it.load(Site.url(set[i].page)) }
            postDelayed(this, 700)
        }
    }

    private fun select(i: Int) {
        val was = bar.at
        bar.mark(i)
        bar.dim(pages[i]?.holds == true)
        val p = pages[i] ?: Page(act, set[i].page).also { pages[i] = it; tabs.addView(it, 0, full()); it.load(Site.url(set[i].page)) }
        pages.forEachIndexed { k, q -> if (q != null && k != i) q.show(false) }
        p.show(stack.isEmpty())
        if (stack.isEmpty()) p.visibility = View.VISIBLE
        if (was != i) { p.alpha = .4f; p.animate().alpha(1f).setDuration(140).start() }
        act.syncBack()
    }

    private fun tap(i: Int) {
        if (bar.dimmed) { pages[bar.at]?.tell("back"); return }
        if (i == bar.at) { pages[i]?.tell("top"); return }
        select(i)
    }

    private fun full() = LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)

    fun inset(sysBottom: Int, ime: Int) {
        val h = (56 * resources.displayMetrics.density).toInt()
        bottom = sysBottom
        bar.layoutParams = (bar.layoutParams as LayoutParams).apply { height = h + sysBottom }
        bar.setPadding(0, 0, 0, sysBottom)
        // 键盘出来时底栏让开，内容只到键盘上沿
        val up = ime > sysBottom
        bar.visibility = if (up) GONE else VISIBLE
        tabs.layoutParams = (tabs.layoutParams as LayoutParams).apply { bottomMargin = if (up) ime else h + sysBottom }
        stack.forEach { it.layoutParams = full().apply { bottomMargin = if (up) ime else 0 } }
        keyboard = if (up) ime else 0
    }
    private var keyboard = 0

    fun top(): Page? = stack.lastOrNull() ?: pages.getOrNull(bar.at)
    fun depth() = stack.size
    fun held(p: Page) { if (p === pages.getOrNull(bar.at)) bar.dim(p.holds) }
    fun atHome() = stack.isEmpty() && bar.at == 0
    fun home() = select(0)

    // ---- 网址往哪里去

    private val SIBLINGS = listOf(setOf("orders.html", "parcels.html"), setOf("seller-orders.html", "seller-parcels.html"))
    /** 走完就不该再回去的页：从这里走开时，新的一页顶替它。 */
    private val PASSING = setOf("request.html", "signin.html", "proven.html", "paid.html")
    private fun name(u: Uri) = (u.lastPathSegment ?: "").let { if (it.endsWith(".html")) it else "index.html" }
    private fun langOf(u: Uri) = u.pathSegments.firstOrNull()?.takeIf { it in App.LANGS && it != "zh" } ?: "zh"
    private fun bare(u: String) = u.substringBefore('#')

    /** 页面里点了链接或脚本换了地址。交回 false 是让内核自己在原处打开。 */
    fun follow(u: Uri, from: Page, tapped: Boolean): Boolean {
        if (!Site.ours(u)) {
            if (!Outside.open(act, u.toString()) && u.scheme == "eravon") from.tell("needEravon", JSONObject().put("link", u.toString()))
            return true
        }
        if (bare(u.toString()) == bare(from.url)) return false
        if (from.tab != null || stack.lastOrNull() == from) {
            val a = name(u); val b = name(Uri.parse(from.url))
            if (langOf(u) == App.lang && SIBLINGS.any { a in it && b in it }) { from.load(u.toString()); return true }
        }
        open(u.toString(), from, tapped)
        return true
    }

    fun open(url: String, from: Page? = null, tapped: Boolean = false) {
        val u = Uri.parse(url)
        if (!Site.ours(u)) { Outside.open(act, url); return }
        // 连点两下只开一次
        val now = SystemClock.uptimeMillis()
        if (url == lastUrl && now - lastAt < 700) return
        lastUrl = url; lastAt = now
        if (langOf(u) != App.lang) { App.lang = langOf(u); begin(); if (isTab(u) >= 0) return }
        val seller = name(u).let { it.startsWith("seller") || it == "sell.html" }
        if (seller && App.role != "seller") { App.role = "seller"; begin() }
        val i = isTab(u)
        if (i >= 0) { clear(true); select(i); return }
        if (App.role == "seller" && isTabOf("buyer", u) >= 0) { App.role = "buyer"; begin(isTabOf("buyer", u)); return }
        if (from != null && !tapped && stack.lastOrNull() == from && name(Uri.parse(from.url)) in PASSING) return replace(url, from)
        push(url)
    }

    private fun isTab(u: Uri) = isTabOf(App.role, u)
    private fun isTabOf(role: String, u: Uri): Int = if (u.query.isNullOrEmpty() && u.fragment.isNullOrEmpty()) rows(role).indexOfFirst { it.page == name(u) } else -1

    fun replace(url: String, from: Page) {
        val u = Uri.parse(url)
        if (!Site.ours(u)) return
        if (stack.lastOrNull() !== from) return open(url, from)
        if (isTab(u) >= 0) return open(url)
        from.load(url)
    }

    fun role(r: String) { if (r in setOf("buyer", "seller") && r != App.role) { App.role = r; begin() } else clear(true) }
    /** 第一次打开选好了要做什么。推广的先落在买家这一排，再打开推广那一页。 */
    fun met(r: String) {
        App.prefs.edit().putBoolean("met", true).apply()
        App.role = if (r == "seller") "seller" else "buyer"
        begin()
        if (r == "promote") push(Site.url("promote.html"))
    }
    fun language(l: String) { if (l in App.LANGS && l != App.lang) { App.lang = l; val met = App.prefs.getBoolean("met", false); begin(bar.at); if (!met) push(Site.url("hello.html")); Watch.channel(act) } }

    // ---- 叠上去与退下来

    private val out = PathInterpolator(.2f, .8f, .2f, 1f)
    private val sign get() = if (App.rtl) -1 else 1

    private fun push(url: String) {
        moving?.end()
        val under: View = stack.lastOrNull() ?: base
        val p = Page(act, null)
        // 先垫在现在这一屏的背后画：停在屏幕外面的话内核不肯画，滑进来就是一张白纸
        p.translationZ = -10f
        addView(p, full().apply { bottomMargin = keyboard })
        stack.add(p)
        p.show(true)
        p.load(url)
        act.syncBack()
        p.whenReady(450) {
            if (p.gone) return@whenReady
            shadeUnder(p)
            place(p, under, 1f)
            p.translationZ = 0f
            slide(p, under, 1f, 0f, 260) { settle() }
        }
        if (stack.size > 9) stack.removeAt(0).let { removeView(it); it.close() }
    }

    fun pop() {
        val p = stack.lastOrNull() ?: return
        // 刚改过东西就退回去：先让下面那一屏动起来，露面时已经在读新的
        if (source != null) { removeCallbacks(spread); spread.run() }
        moving?.end()
        if (stack.lastOrNull() !== p) return
        stack.removeAt(stack.size - 1)
        // 还没滑进来就退：悄悄收掉
        if (p.translationZ < 0) { removeView(p); p.close(); settle(); return }
        reveal()
        val under: View = stack.lastOrNull() ?: base
        shadeUnder(p)
        val from = p.translationX / (width.toFloat().coerceAtLeast(1f) * sign)
        slide(p, under, from, 1f, 220) { removeView(p); p.close(); settle() }
        act.syncBack()
    }

    /** 让下面那一屏先醒过来，滑开时已经是活的。 */
    private fun reveal() {
        val q = stack.lastOrNull()
        if (q != null) q.show(true) else { base.visibility = VISIBLE; pages.getOrNull(bar.at)?.show(true) }
    }

    private fun settle() {
        shade.visibility = GONE
        val q = stack.lastOrNull()
        base.translationX = 0f
        base.visibility = if (q == null) VISIBLE else INVISIBLE
        pages.forEachIndexed { k, t -> t?.show(q == null && k == bar.at) }
        stack.forEach { it.translationX = 0f; it.show(it === q) }
        act.syncBack()
    }

    private fun shadeUnder(p: View) {
        shade.visibility = VISIBLE
        removeView(shade)
        addView(shade, indexOfChild(p).coerceAtLeast(0), full())
    }

    private fun place(p: View, under: View, x: Float) {
        p.translationX = width * x * sign
        under.translationX = -width * .22f * (1 - x) * sign
        shade.alpha = .16f * (1 - x)
    }

    private fun slide(p: View, under: View, a: Float, b: Float, ms: Long, end: () -> Unit) {
        moving?.end()
        moving = ValueAnimator.ofFloat(a, b).apply {
            duration = ms
            interpolator = out
            addUpdateListener { place(p, under, it.animatedValue as Float) }
            addListener(object : AnimatorListenerAdapter() { override fun onAnimationEnd(x: Animator) { moving = null; under.translationX = 0f; end() } })
            start()
        }
    }

    /** 返回手势跟着手指走：0 是没动，1 是到头。 */
    fun drag(f: Float) {
        val p = stack.lastOrNull() ?: return
        if (moving != null) return
        if (shade.visibility != VISIBLE) { val q = stack.getOrNull(stack.size - 2); if (q != null) q.show(true) else { base.visibility = VISIBLE; pages.getOrNull(bar.at)?.show(true) }; shadeUnder(p) }
        place(p, stack.getOrNull(stack.size - 2) ?: base, f * .3f)
    }

    fun undrag() {
        val p = stack.lastOrNull() ?: return
        if (moving != null || shade.visibility != VISIBLE) return
        slide(p, stack.getOrNull(stack.size - 2) ?: base, p.translationX / (width.toFloat().coerceAtLeast(1f) * sign), 0f, 160) { settle() }
    }

    private fun clear(live: Boolean = false) {
        moving?.end()
        stack.forEach { removeView(it); it.close() }
        stack.clear()
        if (live) settle()
    }

    // ---- 各屏之间传话

    /** 有一屏改了东西：看不见的各屏重读；正填着表的不动，下次露面前再读。 */
    fun changed(from: Page) {
        removeCallbacks(spread)
        source = from
        postDelayed(spread, 500)
    }
    private var source: Page? = null
    private val spread = Runnable {
        for (p in pages.filterNotNull() + stack) if (p !== source && !p.gone && !p.keeps) p.reload()
        source = null
    }

    fun tell(name: String, data: JSONObject = JSONObject()) { top()?.tell(name, data) }
    fun tellAll(name: String, data: JSONObject = JSONObject()) = (pages.filterNotNull() + stack).forEach { it.tell(name, data) }
    fun theme() { bar.theme(); (pages.filterNotNull() + stack).forEach { it.theme() } }

    fun badge(b: Int, s: Int) { unread[0] = b; unread[1] = s; paintBadge() }
    private fun paintBadge() = bar.badge(if (App.role == "seller") unread[1] else unread[0])

    /** 内存紧张：看不见的页签先放掉，再点时重开。 */
    fun trim() {
        pages.forEachIndexed { i, p -> if (p != null && i != bar.at && !p.keeps) { tabs.removeView(p); p.close(); pages[i] = null } }
    }
    fun close() { (pages.filterNotNull() + stack).forEach { it.close() } }
}
