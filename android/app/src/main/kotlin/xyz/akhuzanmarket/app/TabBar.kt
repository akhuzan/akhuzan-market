package xyz.akhuzanmarket.app

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

class Tab(val page: String, val icon: Int, val label: String, val badge: Boolean = false)

/** 底栏：手指按下去就变色，不等抬手。 */
@SuppressLint("ViewConstructor")
class TabBar(ctx: Context, private val pick: (Int) -> Unit) : LinearLayout(ctx) {
    private val line = Paint()
    private var cells = listOf<Cell>()
    var at = 0
        private set

    init {
        orientation = HORIZONTAL
        setWillNotDraw(false)
        theme()
    }

    fun set(tabs: List<Tab>, cur: Int, dir: Int = 0) {
        removeAllViews()
        cells = tabs.mapIndexed { i, t -> Cell(context, t) { pick(i) }.also { addView(it, LayoutParams(0, LayoutParams.MATCH_PARENT, 1f)) } }
        mark(cur)
        if (dir != 0) cells.forEach { it.alpha = 0f; it.translationX = dir * 22 * resources.displayMetrics.density; it.animate().alpha(1f).translationX(0f).setDuration(240).setInterpolator(android.view.animation.PathInterpolator(.22f, .9f, .24f, 1f)).start() }
    }

    fun mark(i: Int) { at = i; cells.forEachIndexed { k, c -> c.on(k == i) } }
    fun badge(n: Int) = cells.forEach { it.badge(n) }

    fun theme() {
        setBackgroundColor(context.getColor(R.color.bg))
        line.color = context.getColor(R.color.line)
        cells.forEachIndexed { k, c -> c.on(k == at) }
    }

    /** 页面里开了弹层：底栏一起暗下来，点它等于收弹层。 */
    private val veil = android.graphics.drawable.ColorDrawable(0xFF0A0C0B.toInt()).apply { alpha = 0 }
    var dimmed = false
        private set
    fun dim(on: Boolean) {
        if (on == dimmed) return
        dimmed = on
        foreground = veil
        android.animation.ValueAnimator.ofInt(veil.alpha, if (on) 107 else 0).apply { duration = 200; addUpdateListener { veil.alpha = it.animatedValue as Int }; start() }
    }

    override fun onDraw(c: Canvas) {
        super.onDraw(c)
        c.drawRect(0f, 0f, width.toFloat(), resources.displayMetrics.density.coerceAtLeast(1f), line)
    }

    private class Cell(ctx: Context, private val t: Tab, tap: () -> Unit) : FrameLayout(ctx) {
        private val d = resources.displayMetrics.density
        private val icon = ImageView(ctx).apply { setImageResource(t.icon) }
        private val text = TextView(ctx).apply {
            text = t.label
            // 底栏的字不随系统字号放大：放大了会折行，把图标顶歪
            setTextSize(TypedValue.COMPLEX_UNIT_PX, 11f * d)
            gravity = Gravity.CENTER
            maxLines = 1
        }
        private val dot = TextView(ctx).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_PX, 10.5f * d)
            typeface = Typeface.DEFAULT_BOLD
            setTextColor(Color.WHITE)
            gravity = Gravity.CENTER
            minWidth = (17 * d).toInt()
            setPadding((4 * d).toInt(), 0, (4 * d).toInt(), 0)
            visibility = GONE
        }
        private var on = false

        init {
            val col = LinearLayout(ctx).apply { orientation = VERTICAL; gravity = Gravity.CENTER_HORIZONTAL }
            col.addView(icon, LayoutParams((25 * d).toInt(), (25 * d).toInt()))
            col.addView(text, LinearLayout.LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT).apply { topMargin = (3 * d).toInt() })
            addView(col, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT, Gravity.CENTER))
            addView(dot, LayoutParams(LayoutParams.WRAP_CONTENT, (17 * d).toInt(), Gravity.CENTER_HORIZONTAL or Gravity.TOP).apply { topMargin = (5 * d).toInt() })
            dot.translationX = 13 * d * (if (App.rtl) -1 else 1)
            contentDescription = t.label
            isClickable = true
            isFocusable = true
            setOnClickListener { tap() }
        }

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(e: MotionEvent): Boolean {
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> { icon.animate().scaleX(.86f).scaleY(.86f).setDuration(70).start(); tint(true) }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> { icon.animate().scaleX(1f).scaleY(1f).setDuration(180).start(); tint(on) }
            }
            return super.onTouchEvent(e)
        }

        private fun tint(b: Boolean) {
            val c = context.getColor(if (b) R.color.accent_ink else R.color.ink3)
            icon.imageTintList = ColorStateList.valueOf(c)
            text.setTextColor(c)
        }

        fun on(b: Boolean) {
            on = b
            isSelected = b
            text.typeface = if (b) Typeface.create(Typeface.DEFAULT, 600, false) else Typeface.DEFAULT
            tint(b)
            dot.background = GradientDrawable().apply { cornerRadius = 9 * d; setColor(context.getColor(R.color.red)) }
        }

        fun badge(n: Int) {
            if (!t.badge) return
            dot.visibility = if (n > 0) View.VISIBLE else View.GONE
            dot.text = if (n > 99) "99+" else n.toString()
        }
    }
}
