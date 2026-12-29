package app.museallinone.android.ui

import android.content.Context
import android.graphics.*
import android.view.View

/** Karakter akun. Bentuk dan wajahnya sama dengan `src/creature.ts` di aplikasi laptop. */
enum class Mood { HAPPY, LOADING, WAITING, FAILED, SLEEPING, PUZZLED, SAD }

private val COLORS = intArrayOf(
    0xFF3B9DFF.toInt(), 0xFF14C2A8.toInt(), 0xFF5CCB5F.toInt(), 0xFFF7B918.toInt(), 0xFFFF8A34.toInt(),
    0xFFFF5D5D.toInt(), 0xFFFF6DB3.toInt(), 0xFFA974FF.toInt(), 0xFF6F7DFF.toInt(), 0xFF8EA2BD.toInt(),
)

fun accountColor(index: Int) = COLORS[Math.floorMod(index, COLORS.size)]

private const val INK = 0xFF1D1F2B.toInt()

private val BODIES = listOf(
    "M24 6C39 6 43 10 43 25S39 44 24 44 5 40 5 25 9 6 24 6z",
    "M24 5C35 5 42 18 42 29S34 45 24 45 6 40 6 29 13 5 24 5z",
    "M14 14C15 4 33 4 34 14C45 15 47 30 38 34C37 45 27 46 24 42C21 46 11 45 10 34C1 30 3 15 14 14z",
    "M24 6C32 6 44 24 44 33S36 44 24 44 4 42 4 33 16 6 24 6z",
    "M7 25C7 1 41 1 41 25V42Q36.750 47 32.500 42T24 42 15.500 42 7 42z",
    "M24 10C38 10 45 18 45 28S36 43 24 43 3 38 3 28 10 10 24 10z",
).map(::svgPath)

private val ANTENNA = svgPath("M24 11V4")
private val LEAF_STEM = svgPath("M24 11q0-5 2-7")
private val LEAF = svgPath("M26 4q8-4 9 1q-4 5-9-1z")

/** Perintah path SVG yang dipakai di atas: M L H V C S Q T Z, besar maupun kecil. */
private fun svgPath(d: String): Path {
    val tokens = Regex("[A-Za-z]|-?(\\d*\\.)?\\d+").findAll(d).map { it.value }.toList()
    val path = Path()
    var i = 0
    var cmd = 'M'
    var x = 0f
    var y = 0f
    var cx = 0f
    var cy = 0f
    var last = ' '
    while (i < tokens.size) {
        if (tokens[i][0].isLetter()) cmd = tokens[i++][0]
        val rel = cmd.isLowerCase()
        val kind = cmd.uppercaseChar()
        fun n() = tokens[i++].toFloat()
        fun px() = n() + if (rel) x else 0f
        fun py() = n() + if (rel) y else 0f
        val mirrorX = if ((kind == 'S' && last in "CS") || (kind == 'T' && last in "QT")) 2 * x - cx else x
        val mirrorY = if ((kind == 'S' && last in "CS") || (kind == 'T' && last in "QT")) 2 * y - cy else y
        when (kind) {
            'M' -> {
                val a = px()
                val b = py()
                path.moveTo(a, b)
                x = a
                y = b
                cmd = if (rel) 'l' else 'L'
            }
            'L' -> {
                val a = px()
                val b = py()
                path.lineTo(a, b)
                x = a
                y = b
            }
            'H' -> {
                x = px()
                path.lineTo(x, y)
            }
            'V' -> {
                y = py()
                path.lineTo(x, y)
            }
            'C', 'S' -> {
                val x1 = if (kind == 'C') px() else mirrorX
                val y1 = if (kind == 'C') py() else mirrorY
                cx = px()
                cy = py()
                val a = px()
                val b = py()
                path.cubicTo(x1, y1, cx, cy, a, b)
                x = a
                y = b
            }
            'Q', 'T' -> {
                cx = if (kind == 'Q') px() else mirrorX
                cy = if (kind == 'Q') py() else mirrorY
                val a = px()
                val b = py()
                path.quadTo(cx, cy, a, b)
                x = a
                y = b
            }
            'Z' -> path.close()
        }
        last = kind
    }
    return path
}

class CreatureView(context: Context, private val colorIndex: Int, seed: String, private val mood: Mood) : View(context) {
    private val hash: Int = seed.fold(0x811C9DC5.toInt()) { h, c -> (h xor c.code) * 16777619 }
    private val body = BODIES[(Integer.toUnsignedLong(hash) % BODIES.size).toInt()]
    private val tuft = (hash ushr 8) % 3
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val shine = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        val box = RectF().also { body.computeBounds(it, true) }
        shader = RadialGradient(
            .34f, .26f, .8f,
            intArrayOf(0x73FFFFFF, 0x00FFFFFF, 0x38000000), floatArrayOf(0f, .5f, 1f), Shader.TileMode.CLAMP,
        ).apply {
            setLocalMatrix(Matrix().apply { setScale(box.width(), box.height()); postTranslate(box.left, box.top) })
        }
    }

    private val fluff = DashPathEffect(floatArrayOf(.1f, 3f), 0f)

    init {
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    override fun onDraw(canvas: Canvas) {
        val scale = minOf(width, height) / 48f
        canvas.translate((width - 48 * scale) / 2, (height - 48 * scale) / 2)
        canvas.scale(scale, scale)
        val color = accountColor(colorIndex)
        if (tuft == 1) {
            stroke(canvas, ANTENNA, color, 2.4f)
            dot(canvas, 24f, 3.5f, 3f, color)
        } else if (tuft == 2) {
            stroke(canvas, LEAF_STEM, color, 2.4f)
            fill(canvas, LEAF, color)
        }
        paint.pathEffect = fluff
        stroke(canvas, body, color, 2.6f)
        paint.pathEffect = null
        fill(canvas, body, color)
        canvas.drawPath(body, shine)
        face(canvas)
    }

    private fun fill(canvas: Canvas, path: Path, color: Int) {
        paint.style = Paint.Style.FILL
        paint.color = color
        canvas.drawPath(path, paint)
    }

    private fun stroke(canvas: Canvas, path: Path, color: Int, width: Float) {
        paint.style = Paint.Style.STROKE
        paint.strokeCap = Paint.Cap.ROUND
        paint.strokeJoin = Paint.Join.ROUND
        paint.strokeWidth = width
        paint.color = color
        canvas.drawPath(path, paint)
    }

    private fun dot(canvas: Canvas, x: Float, y: Float, r: Float, color: Int) {
        paint.style = Paint.Style.FILL
        paint.color = color
        canvas.drawCircle(x, y, r, paint)
    }

    private fun line(canvas: Canvas, d: String) = stroke(canvas, svgPath(d), INK, 2.4f)

    private fun eyes(canvas: Canvas, dx: Float = 0f, dy: Float = 0f) {
        for (x in floatArrayOf(18f, 30f)) {
            paint.style = Paint.Style.FILL
            paint.color = Color.WHITE
            canvas.drawOval(x - 4.8f, 23 - 5.6f, x + 4.8f, 23 + 5.6f, paint)
            dot(canvas, x + dx, 23.5f + dy, 2.7f, INK)
            dot(canvas, x + dx + .9f, 22.5f + dy, .9f, Color.WHITE)
        }
    }

    private fun face(canvas: Canvas) {
        when (mood) {
            Mood.HAPPY -> {
                eyes(canvas)
                line(canvas, "M19.500 32q4.500 4.500 9 0")
            }
            Mood.LOADING -> {
                eyes(canvas, 0f, -2f)
                dot(canvas, 24f, 33f, 2.2f, INK)
            }
            Mood.WAITING -> {
                eyes(canvas, 2f)
                line(canvas, "M20.500 33h7")
            }
            Mood.FAILED -> {
                line(canvas, "M14.500 19l6 4-6 4M33.500 19l-6 4 6 4")
                line(canvas, "M17 35q2.300-4 4.600 0t4.800 0t4.600 0")
            }
            Mood.SLEEPING -> {
                line(canvas, "M14 23q4 4 8 0M26 23q4 4 8 0")
                line(canvas, "M21.500 33q2.500 2 5 0")
            }
            Mood.PUZZLED -> {
                eyes(canvas)
                line(canvas, "M27 14.500l7-2.500")
                dot(canvas, 24f, 33.5f, 2.5f, INK)
            }
            Mood.SAD -> {
                eyes(canvas, 0f, 2f)
                line(canvas, "M20 35q4-4 8 0")
            }
        }
    }
}
