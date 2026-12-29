package app.museallinone.android.ui

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.text.InputType
import android.text.TextWatcher
import android.text.Editable
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.*
import app.museallinone.android.R

/*
 * Pembuat tampilan kecil. Warna diambil dari res/values dan values-night, ukuran teks
 * dalam sp supaya ikut ukuran huruf HP, sasaran sentuh paling kecil 48 dp.
 */

fun Context.dp(value: Int) = (value * resources.displayMetrics.density).toInt()

fun Context.color(id: Int) = getColor(id)

fun View.dp(value: Int) = context.dp(value)

fun Context.shape(color: Int, radius: Int = 18, stroke: Int? = null) = GradientDrawable().apply {
    setColor(color)
    cornerRadius = dp(radius).toFloat()
    stroke?.let { setStroke(dp(1), it) }
}

fun Context.ripple(color: Int, radius: Int = 18, stroke: Int? = null) = RippleDrawable(
    ColorStateList.valueOf((color(R.color.text) and 0x00FFFFFF) or 0x22000000),
    shape(color, radius, stroke),
    shape(-1, radius),
)

fun Context.text(value: CharSequence, size: Int = 16, color: Int = R.color.text, bold: Boolean = false) =
    TextView(this).apply {
        text = value
        setTextSize(TypedValue.COMPLEX_UNIT_SP, size.toFloat())
        setTextColor(color(color))
        if (bold) typeface = Typeface.DEFAULT_BOLD
    }

fun Context.title(value: CharSequence) = text(value, 20, bold = true).apply { isAccessibilityHeading = true }

fun Context.hint(value: CharSequence) = text(value, 14, R.color.text2)

enum class Kind { PLAIN, PRIMARY, DANGER }

fun Context.button(label: CharSequence, kind: Kind = Kind.PLAIN, click: () -> Unit) = Button(this).apply {
    text = label
    isAllCaps = false
    stateListAnimator = null
    setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
    minHeight = dp(48)
    minimumHeight = dp(48)
    minWidth = dp(48)
    minimumWidth = dp(48)
    setPadding(dp(16), dp(10), dp(16), dp(10))
    val (back, front) = when (kind) {
        Kind.PLAIN -> R.color.selected to R.color.text
        Kind.PRIMARY -> R.color.text to R.color.main
        Kind.DANGER -> R.color.danger to R.color.main
    }
    background = ripple(color(back))
    setTextColor(color(front))
    setOnClickListener { click() }
}

fun Button.busy(yes: Boolean) {
    isEnabled = !yes
    alpha = if (yes) .5f else 1f
}

/** Baris daftar yang bisa ditekan: judul, keterangan di bawahnya. */
fun Context.row(label: CharSequence, note: CharSequence? = null, color: Int = R.color.text, click: () -> Unit) =
    column().apply {
        background = ripple(0)
        minimumHeight = dp(52)
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(12), dp(8), dp(12), dp(8))
        addView(text(label, 16, color))
        note?.let { addView(hint(it)) }
        isFocusable = true
        setOnClickListener { click() }
    }

fun Context.column() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }

fun Context.line() = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }

/** Kotak peringatan: teks berwarna peringatan di dalam bingkai. */
fun Context.warnBox(value: CharSequence) = text(value, 14, R.color.warn).apply {
    background = shape(color(R.color.panel), 14, color(R.color.line))
    setPadding(dp(12), dp(10), dp(12), dp(10))
}

/** Menambah anak selebar induk dengan jarak di atasnya. */
fun <T : View> LinearLayout.put(view: T, top: Int = 8, width: Int = MATCH_PARENT): T {
    addView(view, LinearLayout.LayoutParams(width, WRAP_CONTENT).apply { topMargin = context.dp(top) })
    return view
}

fun Context.creatureView(parent: LinearLayout, color: Int, seed: String, mood: Mood, size: Int, top: Int = 0) {
    parent.addView(
        CreatureView(this, color, seed, mood),
        LinearLayout.LayoutParams(dp(size), dp(size)).apply {
            topMargin = dp(top)
            if (parent.orientation == LinearLayout.VERTICAL) gravity = Gravity.CENTER_HORIZONTAL
        },
    )
}

/** Isian satu baris. Isinya disimpan lewat [changed] supaya tidak hilang saat layar digambar ulang. */
fun Context.field(label: String, value: String, type: Int = InputType.TYPE_CLASS_TEXT, changed: (String) -> Unit) =
    EditText(this).apply {
        hint = label
        contentDescription = label
        inputType = type
        setText(value)
        setSelection(text.length)
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
        setTextColor(color(R.color.text))
        setHintTextColor(color(R.color.text2))
        background = shape(color(R.color.panel), 14, color(R.color.line))
        minHeight = dp(52)
        setPadding(dp(14), dp(10), dp(14), dp(10))
        importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
        addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable?) = changed(s?.toString().orEmpty())
        })
    }
