package io.github.isweat.mixtape.media

import android.webkit.WebView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.util.Locale

/**
 * Tells the page how much of its edges the system covers. Old WebViews do not say it
 * through `env(safe-area-inset-*)`; the styles keep the larger of the two answers.
 */
object SafeArea {
    /** The page may not be there yet when the sizes are first known. */
    private val RETRIES_MS = longArrayOf(0, 500, 2_000, 5_000, 10_000)

    fun follow(webView: WebView) {
        var script: String? = null
        ViewCompat.setOnApplyWindowInsetsListener(webView) { view, insets ->
            val covered = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val density = view.resources.displayMetrics.density
            val sides = mapOf(
                "top" to covered.top,
                "right" to covered.right,
                "bottom" to covered.bottom,
                "left" to covered.left,
            )
            script = sides.entries.joinToString("") { (side, pixels) ->
                val size = String.format(Locale.ROOT, "%.1fpx", pixels / density)
                "document.documentElement.style.setProperty('--native-inset-$side','$size');"
            }
            script?.let { webView.evaluateJavascript(it, null) }
            // The WebView still gets them: newer ones use them themselves.
            ViewCompat.onApplyWindowInsets(view, insets)
        }
        for (delay in RETRIES_MS) {
            webView.postDelayed({
                ViewCompat.requestApplyInsets(webView)
                script?.let { webView.evaluateJavascript(it, null) }
            }, delay)
        }
    }
}
