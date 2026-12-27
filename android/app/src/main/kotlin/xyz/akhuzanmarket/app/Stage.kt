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

    // ---- 备着一个空内核：新开一屏、背后重读时拿来就用，不在动画当口现造

    private var spare: Leaf? = null
    private val warm = Runnable { if (spare == null && !act.isDestroyed && !small()) calm { if (spare == null && !act.isDestroyed) spare = Leaf(act) } }
    private fun small() = act.getSystemService(android.app.ActivityManager::class.java).let { it.isLowRamDevice || it.memoryClass < 192 }
    fun leaf(): Leaf { val l = spare ?: Leaf(act); spare = null; removeCallbacks(warm); postDelayed(warm, 900); return l }

    /** 手上没有动画时再做：重活不压在滑动的当口。 */
    fun calm(f: () -> Unit) { if (moving != null || swap != null) postDelayed({ calm(f) }, 50) else f() }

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

    /** 重新摆一遍：第一次打开、换语言走这里。上面盖着一屏的，等底下新的画好了，它再淡开。 */
    fun begin(at: Int = 0) {
        came = null
        swap?.end()
        moving?.end()
        val cover = stack.lastOrNull()
        for (p in stack) if (p !== cover) { removeView(p); p.close() }
        stack.clear()
        removeCallbacks(ahead)
        layoutDirection = if (App.rtl) LAYOUT_DIRECTION_RTL else LAYOUT_DIRECTION_LTR
        all().forEach { it.close() }
        tabs.removeAllViews()
        queue.clear()
        shown = null
        seen = null
        sides = App.ROLES.associateWith { Side(rows(it)) }
        bar.set(side.tabs, at)
        paintBadge()
        go(App.role, at)
        settle()
        postDelayed(ahead, 1400)
        if (cover != null) lift(cover)
    }

    private fun lift(cover: Page) {
        val p = shown ?: return
        p.whenReady(1500) { p.whenDrawn(120) { calm {
            p.late()
            cover.animate().alpha(0f).setDuration(170).withEndAction { removeView(cover); cover.close() }.start()
        } } }
    }

    private fun page(s: Side, i: Int) = s.pages[i] ?: Page(act, s.tabs[i].page, sides.entries.first { it.value === s }.key).also { s.pages[i] = it; tabs.addView(it, 0, full()); it.visibility = INVISIBLE; it.load(Site.url(s.tabs[i].page)) }

    /** 第一屏好了之后，趁闲着备好其余页签，再备好另外两边露面的那一屏：点过去就是现成的。内存小的手机不备。 */
    private val ahead = object : Runnable {
        override fun run() {
            if (act.isDestroyed || !App.front || small()) return
            val i = pages.indices.firstOrNull { pages[it] == null }
            val other = sides.values.firstOrNull { it.pages[it.at] == null }
            if (i == null && other == null) return
            if (moving == null && swap == null) { if (other != null) page(other, other.at) else page(side, i!!) }
            postDelayed(this, 700)
        }
    }

    /** shown 是该露面的一屏，seen 是此刻真露着的一屏：连着点几下时，两者会差一会儿。 */
    private var shown: Page? = null
    private var seen: Page? = null

    private var swap: ValueAnimator? = null
    private val quick = PathInterpolator(.22f, .9f, .24f, 1f)

    /** 记下换到了哪一边的第几个：底栏当场换，网页那一头随后跟上。 */
    private fun mark(role: String, i: Int, dir: Int = 0): Page {
        if (role != App.role) { App.role = role; bar.set(side.tabs, i, dir); paintBadge() } else bar.mark(i)
        side.at = i
        val p = page(side, i)
        bar.dim(p.holds)
        shown?.let { if (it !== p && it.menu) it.tell("back") }
        shown = p
        act.syncBack()
        return p
    }

    /**
     * 换到哪一边的第几个页签。换一边：两屏并排整页滑过去；换页签：新的一屏顺着方向轻轻推上来，盖住旧的。
     * 备好的一屏当场就动；还没画好的，旧的先留在原处，不露白。
     */
    private fun go(role: String, i: Int) {
        swap?.end()
        val turned = role != App.role
        val dir = (if (turned) App.ROLES.indexOf(role) - App.ROLES.indexOf(App.role) else i - bar.at).coerceIn(-1, 1) * (if (App.rtl) -1 else 1)
        val p = mark(role, i, dir)
        val was = seen?.takeIf { !it.gone }
        if (stack.isNotEmpty() || was == null || was === p || width == 0) { seen = p; tidy(); return }
        // 先垫在旧的底下画，画好了再动
        was.bringToFront()
        p.show(true)
        p.whenReady(1200) { p.whenDrawn(90) {
            val old = seen
            if (shown !== p || p.gone || old === p || stack.isNotEmpty()) return@whenDrawn
            p.late()
            seen = p
            if (old == null || old.gone) { tidy(); return@whenDrawn }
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

    /** 从点进去的一屏回到某个页签：底下先换好、画好，再把上面这一屏滑开。 */
    private fun land(role: String, i: Int) {
        swap?.end()
        moving?.end()
        val top = stack.lastOrNull() ?: return go(role, i)
        for (p in stack) if (p !== top) { removeView(p); p.close() }
        stack.clear()
        stack.add(top)
        val p = mark(role, i)
        seen = p
        base.visibility = VISIBLE
        all().forEach { it.show(it === p) }
        p.whenReady(900) { p.whenDrawn(90) {
            if (stack.lastOrNull() !== top) return@whenDrawn
            p.late()
            stack.clear()
            shadeUnder(top)
            slide(top, base, 0f, 1f, 220) { removeView(top); top.close(); settle() }
            act.syncBack()
        } }
    }

    /** 上面还盖着一屏时，底下悄悄换到另一边。 */
    private fun quiet(role: String) {
        val was = App.role
        if (role == was || stack.isEmpty()) return
        seen = mark(role, sides.getValue(role).at)
        came = was
        act.syncBack()
    }

    /** 只留该露面的那一屏。 */
    private fun tidy() = all().forEach { it.show(stack.isEmpty() && (it === shown || it === seen)) }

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
            if (langOf(u) == App.lang && SIBLINGS.any { a in it && b in it }) { from.flip(u.toString()); return true }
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
        if (want != null) { if (want != App.role) came = App.role; val i = isTabOf(want, u); if (stack.isEmpty()) go(want, i) else land(want, i); act.syncBack(); return }
        // 卖家的内页：滑进来盖住之后，底下那一边再换成卖家的，退回来才对得上
        val to = if (name(u).let { it.startsWith("seller") || it == "sell.html" }) "seller" else App.role
        // 走完就不再回去的那一屏，等新的盖住它再收掉
        push(url, to, from?.takeIf { !tapped && stack.lastOrNull() == it && name(Uri.parse(it.url)) in PASSING })
    }

    private fun isTab(u: Uri) = isTabOf(App.role, u)
    private fun isTabOf(role: String, u: Uri): Int = if (u.query.isNullOrEmpty() && u.fragment.isNullOrEmpty()) rows(role).indexOfFirst { it.page == name(u) } else -1

    fun replace(url: String, from: Page) {
        val u = Uri.parse(url)
        if (!Site.ours(u)) return
        if (stack.lastOrNull() !== from) return open(url, from)
        if (isTab(u) >= 0) return open(url)
        from.renew(url)
    }

    fun role(r: String) { came = null; if (r !in App.ROLES) return; if (stack.isNotEmpty()) land(r, sides.getValue(r).at) else if (r != App.role) go(r, sides.getValue(r).at) }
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

    private fun push(url: String, to: String = App.role, gone: Page? = null) {
        swap?.end()
        moving?.end()
        val under: View = stack.lastOrNull() ?: base
        val p = Page(act, null, to)
        // 先垫在现在这一屏的背后画：停在屏幕外面的话内核不肯画，滑进来就是一张白纸
        p.translationZ = -10f
        addView(p, full().apply { bottomMargin = keyboard })
        stack.add(p)
        p.show(true)
        p.load(url)
        act.syncBack()
        p.whenReady(420) { p.whenDrawn(90) {
            if (p.gone || p !in stack) return@whenDrawn
            p.late()
            shadeUnder(p)
            place(p, under, 1f)
            p.translationZ = 0f
            slide(p, under, 1f, 0f, 260) {
                if (gone != null && stack.remove(gone)) { removeView(gone); gone.close() }
                settle()
                if (to != App.role) quiet(to)
            }
        } }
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
        val q = reveal()
        val under: View = stack.lastOrNull() ?: base
        act.syncBack()
        // 下面那一屏刚醒过来，等它画出一帧再滑开
        val run = { if (!p.gone) { shadeUnder(p); slide(p, under, p.translationX / (width.toFloat().coerceAtLeast(1f) * sign), 1f, 220) { removeView(p); p.close(); settle() } } }
        if (q == null) run() else q.whenDrawn(60, run)
    }

    /** 让下面那一屏先醒过来，滑开时已经是活的。 */
    private fun reveal(): Page? {
        val q = stack.lastOrNull()
        if (q != null) q.show(true) else { base.visibility = VISIBLE; shown?.show(true); seen = shown }
        return q ?: shown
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

    /** 有一屏改了东西：别的各屏在背后重读，一次一屏，画好了换上；正填着表的不动。 */
    fun changed(from: Page) {
        removeCallbacks(spread)
        source = from
        postDelayed(spread, 200)
    }
    private var source: Page? = null
    private val queue = ArrayDeque<Page>()
    private var pumping = false
    private val spread = Runnable {
        val near = stack.reversed() + pages.filterNotNull()
        for (p in near) if (p !== source && !p.gone && !p.keeps && p !in queue) queue.add(p)
        // 另外两边的先记下，露面时再读，免得十来屏一起动
        for (p in all()) if (p !in near && p !== source) p.stale = true
        source = null
        pump()
    }
    private fun pump() {
        if (pumping) return
        val p = queue.removeFirstOrNull() ?: return
        if (p.gone) return pump()
        pumping = true
        calm { p.dropHalf(); p.again { pumping = false; pump() } }
    }

    fun tell(name: String, data: JSONObject = JSONObject()) { top()?.tell(name, data) }
    fun tellAll(name: String, data: JSONObject = JSONObject()) = (all() + stack).forEach { it.tell(name, data) }
    fun theme() { bar.theme(); (all() + stack).forEach { it.theme() } }

    fun badge(b: Int, s: Int) { unread[0] = b; unread[1] = s; paintBadge() }
    private fun paintBadge() = bar.badge(if (App.role == "seller") unread[1] else unread[0])

    /** 内存紧张：看不见的页签先放掉，再点时重开。 */
    fun trim() {
        for (s in sides.values) s.pages.forEachIndexed { i, p -> if (p != null && p !== shown && !p.keeps) { tabs.removeView(p); p.close(); s.pages[i] = null } else p?.dropHalf() }
        spare?.close(); spare = null; removeCallbacks(warm)
    }
    fun close() { removeCallbacks(warm); spare?.close(); spare = null; (all() + stack).forEach { it.close() } }
}
