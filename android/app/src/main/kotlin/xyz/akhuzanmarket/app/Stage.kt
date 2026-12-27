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
 * 整个舞台：最下面一排是这一边的页签，标题旁的小键切换买家、卖家与推广，点进去的页从侧面滑进来叠在上面。
 * 三边各有自己的一套页签屏，换过去再换回来，还停在原来那一处。
 * 一条网址往哪里去只在这里定：页签的页切过去，同一页的两半就地换，其余另开一屏，外站交给系统。
 */
@SuppressLint("ViewConstructor")
class Stage(private val act: MainActivity) : FrameLayout(act) {
    private val base = FrameLayout(act)
    private val tabs = FrameLayout(act)
    private val shade = View(act).apply { setBackgroundColor(0xFF000000.toInt()); alpha = 0f; visibility = GONE }
    val bar = TabBar(act) { tap(it) }
    private class Side(val tabs: List<Tab>) { val pages = arrayOfNulls<Page>(tabs.size); var at = 0 }
    private var sides = App.ROLES.associateWith { Side(rows(it)) }
    private val side get() = sides.getValue(App.role)
    private val pages get() = side.pages
    private fun all() = sides.values.flatMap { it.pages.filterNotNull() }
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

    private fun rows(role: String) = if (role == "promote") listOf(
        Tab("promote.html", R.drawable.ic_link, App.w("promote")), Tab("me.html", R.drawable.ic_me, App.w("me")),
    ) else if (role == "seller") listOf(
        Tab("seller.html", R.drawable.ic_grid, App.w("items")), Tab("seller-agent.html", R.drawable.ic_link, App.w("agents")),
        Tab("seller-messages.html", R.drawable.ic_chat, App.w("messages"), true), Tab("seller-orders.html", R.drawable.ic_orders, App.w("orders")), Tab("seller-shop.html", R.drawable.ic_shop, App.w("shop")),
    ) else listOf(
        Tab("agents.html", R.drawable.ic_home, App.w("agents")), Tab("goods.html", R.drawable.ic_grid, App.w("items")),
        Tab("messages.html", R.drawable.ic_chat, App.w("messages"), true), Tab("orders.html", R.drawable.ic_orders, App.w("orders")), Tab("me.html", R.drawable.ic_me, App.w("me")),
    )

    /** 重新摆一遍：第一次打开与换语言走这里。 */
    fun begin(at: Int = 0) {
        came = null
        clear()
        removeCallbacks(ahead)
        layoutDirection = if (App.rtl) LAYOUT_DIRECTION_RTL else LAYOUT_DIRECTION_LTR
        all().forEach { it.close() }
        tabs.removeAllViews()
        sides = App.ROLES.associateWith { Side(rows(it)) }
        bar.set(side.tabs, at)
        paintBadge()
        go(App.role, at)
        settle()
        postDelayed(ahead, 1400)
    }

    private fun page(s: Side, i: Int) = s.pages[i] ?: Page(act, s.tabs[i].page, sides.entries.first { it.value === s }.key).also { s.pages[i] = it; tabs.addView(it, 0, full()); it.visibility = INVISIBLE; it.load(Site.url(s.tabs[i].page)) }

    /** 第一屏好了之后，趁闲着备好其余页签，再备好另外两边露面的那一屏：点过去就是现成的。内存小的手机不备。 */
    private val ahead = object : Runnable {
        override fun run() {
            if (act.isDestroyed || !App.front || act.getSystemService(android.app.ActivityManager::class.java).let { it.isLowRamDevice || it.memoryClass < 192 }) return
            val i = pages.indices.firstOrNull { pages[it] == null }
            val other = sides.values.firstOrNull { it.pages[it.at] == null }
            if (i == null && other == null) return
            if (moving == null) { if (other != null) page(other, other.at) else page(side, i!!) }
            postDelayed(this, 700)
        }
    }

    private var shown: Page? = null

    private var swap: ValueAnimator? = null
    private val quick = PathInterpolator(.22f, .9f, .24f, 1f)

    /**
     * 换到哪一边的第几个页签。换一边：两屏并排整页滑过去；换页签：新的一屏顺着方向轻轻推上来，盖住旧的。
     * 备好的一屏当场就动；还没备好的至多等四分之一秒，先动起来再补内容。
     */
    private fun go(role: String, i: Int) {
        swap?.end()
        val old = shown?.takeIf { !it.gone }
        val turned = role != App.role
        val dir = (if (turned) App.ROLES.indexOf(role) - App.ROLES.indexOf(App.role) else i - bar.at).coerceIn(-1, 1) * (if (App.rtl) -1 else 1)
        if (turned) { App.role = role; bar.set(side.tabs, i, dir); paintBadge() } else bar.mark(i)
        side.at = i
        val p = page(side, i)
        bar.dim(p.holds)
        if (old !== p) old?.let { if (it.menu) it.tell("back") }
        shown = p
        act.syncBack()
        if (stack.isNotEmpty() || old == null || old === p || width == 0) { tidy(); return }
        // 先垫在旧的底下画，画好了再动，中间不露白
        old.bringToFront()
        p.show(true)
        p.whenReady(250) { p.whenDrawn(90) {
            if (shown !== p || p.gone || old.gone) return@whenDrawn
            val far = if (turned) width.toFloat() else 34 * resources.displayMetrics.density
            p.bringToFront()
            swap = ValueAnimator.ofFloat(0f, 1f).apply {
                duration = if (turned) 270 else 190
                interpolator = quick
                addUpdateListener {
                    val f = it.animatedValue as Float
                    p.translationX = dir * far * (1 - f)
                    if (turned) old.translationX = -dir * far * f else p.alpha = (f * 1.6f).coerceAtMost(1f)
                }
                addListener(object : AnimatorListenerAdapter() { override fun onAnimationEnd(x: Animator) {
                    swap = null
                    for (q in listOf(old, p)) { q.translationX = 0f; q.alpha = 1f }
                    tidy()
                } })
                start()
            }
        } }
    }

    /** 只留该露面的那一屏。 */
    private fun tidy() = all().forEach { it.show(stack.isEmpty() && it === shown) }

    private fun select(i: Int) = go(App.role, i)

    private fun tap(i: Int) {
        if (bar.dimmed) { shown?.tell("back"); return }
        if (i == bar.at) { shown?.tell("top"); return }
        came = null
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

    fun top(): Page? = stack.lastOrNull() ?: shown
    fun depth() = stack.size
    fun held(p: Page) { if (p === shown) bar.dim(p.holds) }
    /** 点链接换到另一边来的：返回键先回到原来那一边、原来那一页。用小键换的不算，那是人自己要换。 */
    private var came: String? = null
    fun atHome() = stack.isEmpty() && bar.at == 0 && came == null
    fun home() { val c = came; came = null; if (c != null && c != App.role) go(c, sides.getValue(c).at) else select(0) }

    // ---- 网址往哪里去

    private val SIBLINGS = listOf(setOf("orders.html", "parcels.html"), setOf("seller-orders.html", "seller-parcels.html"))
    /** 走完就不该再回去的页：从这里走开时，新的一页顶替它。 */
    private val PASSING = setOf("request.html", "signin.html", "proven.html", "paid.html")
    private fun name(u: Uri) = (u.lastPathSegment ?: "").let { if (it.endsWith(".html")) it else "index.html" }
    /** 网站的首页在应用里就是代购那一页。 */
    private fun mapped(u: Uri): Uri = if (Site.ours(u) && name(u) == "index.html") u.buildUpon().path((if (langOf(u) == "zh") "/" else "/${langOf(u)}/") + "agents.html").build() else u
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

    fun open(link: String, from: Page? = null, tapped: Boolean = false) {
        val u = mapped(Uri.parse(link)); val url = u.toString()
        if (!Site.ours(u)) { Outside.open(act, url); return }
        // 连点两下只开一次
        val now = SystemClock.uptimeMillis()
        if (url == lastUrl && now - lastAt < 700) return
        lastUrl = url; lastAt = now
        if (langOf(u) != App.lang) { App.lang = langOf(u); begin(); if (isTab(u) >= 0) return }
        val want = App.ROLES.sortedBy { it != App.role }.firstOrNull { isTabOf(it, u) >= 0 }
        if (want != null) { val was = App.role; clear(true); if (want != was) came = was; go(want, isTabOf(want, u)); act.syncBack(); return }
        // 卖家的内页：底下那一边也换成卖家的，退回来才对得上
        if (App.role != "seller" && name(u).let { it.startsWith("seller") || it == "sell.html" }) { val was = App.role; go("seller", sides.getValue("seller").at); came = was }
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

    fun role(r: String) { came = null; clear(true); if (r in App.ROLES && r != App.role) go(r, sides.getValue(r).at) }
    /** 第一次打开选好了要做什么。 */
    fun met(r: String) {
        App.prefs.edit().putBoolean("met", true).apply()
        if (r in App.ROLES) App.role = r
        begin()
    }
    fun language(l: String) { if (l in App.LANGS && l != App.lang) { App.lang = l; val met = App.prefs.getBoolean("met", false); begin(bar.at); if (!met) push(Site.url("hello.html")); Watch.channel(act) } }

    // ---- 叠上去与退下来

    private val out = PathInterpolator(.2f, .8f, .2f, 1f)
    private val sign get() = if (App.rtl) -1 else 1

    private fun push(url: String) {
        swap?.end()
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
        if (q != null) q.show(true) else { base.visibility = VISIBLE; shown?.show(true) }
    }

    private fun settle() {
        shade.visibility = GONE
        val q = stack.lastOrNull()
        base.translationX = 0f
        base.visibility = if (q == null) VISIBLE else INVISIBLE
        tidy()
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
        if (shade.visibility != VISIBLE) { val q = stack.getOrNull(stack.size - 2); if (q != null) q.show(true) else { base.visibility = VISIBLE; shown?.show(true) }; shadeUnder(p) }
        place(p, stack.getOrNull(stack.size - 2) ?: base, f * .3f)
    }

    fun undrag() {
        val p = stack.lastOrNull() ?: return
        if (moving != null || shade.visibility != VISIBLE) return
        slide(p, stack.getOrNull(stack.size - 2) ?: base, p.translationX / (width.toFloat().coerceAtLeast(1f) * sign), 0f, 160) { settle() }
    }

    private fun clear(live: Boolean = false) {
        swap?.end()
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
        val near = pages.filterNotNull() + stack
        for (p in near) if (p !== source && !p.gone && !p.keeps) p.reload()
        // 另外两边的先记下，露面时再读，免得十来屏一起动
        for (p in all()) if (p !in near && p !== source) p.stale = true
        source = null
    }

    fun tell(name: String, data: JSONObject = JSONObject()) { top()?.tell(name, data) }
    fun tellAll(name: String, data: JSONObject = JSONObject()) = (all() + stack).forEach { it.tell(name, data) }
    fun theme() { bar.theme(); (all() + stack).forEach { it.theme() } }

    fun badge(b: Int, s: Int) { unread[0] = b; unread[1] = s; paintBadge() }
    private fun paintBadge() = bar.badge(if (App.role == "seller") unread[1] else unread[0])

    /** 内存紧张：看不见的页签先放掉，再点时重开。 */
    fun trim() {
        for (s in sides.values) s.pages.forEachIndexed { i, p -> if (p != null && p !== shown && !p.keeps) { tabs.removeView(p); p.close(); s.pages[i] = null } }
    }
    fun close() { (all() + stack).forEach { it.close() } }
}
