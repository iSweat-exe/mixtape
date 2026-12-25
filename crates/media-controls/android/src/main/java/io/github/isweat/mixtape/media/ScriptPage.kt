package io.github.isweat.mixtape.media

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * Runs a foreign script in a web view that is never shown, without network nor files, and
 * destroyed afterwards. `page` starts the script and hands back what it returns.
 *
 * To be made and started on the main thread, where `done` is called: with the text, or with
 * null and what went wrong.
 */
class ScriptPage(
    activity: Activity,
    private val page: String,
    private val script: String,
    private val input: String,
    private val done: (String?, String?) -> Unit,
) {
    private val main = Handler(Looper.getMainLooper())
    private val view = WebView(activity)
    private var finished = false
    private val tooLong = Runnable { finish(null, "the script took too long") }

    /** What the page finds as `host`. Called on a thread of the web view. */
    inner class Host {
        @JavascriptInterface
        fun script(): String = script

        @JavascriptInterface
        fun input(): String = input

        @JavascriptInterface
        fun done(text: String) {
            main.post { finish(text, null) }
        }

        @JavascriptInterface
        fun failed(error: String) {
            main.post { finish(null, error) }
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    fun start() {
        view.settings.javaScriptEnabled = true
        view.settings.blockNetworkLoads = true
        view.settings.allowFileAccess = false
        view.settings.allowContentAccess = false
        view.addJavascriptInterface(Host(), "host")
        view.webViewClient = object : WebViewClient() {
            // The page stays where it is.
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) = true

            // Out of memory: without this answer, the application would be closed too.
            override fun onRenderProcessGone(
                view: WebView,
                detail: RenderProcessGoneDetail,
            ): Boolean {
                finish(null, "the script was stopped by the system")
                return true
            }
        }
        main.postDelayed(tooLong, LIMIT_MS)
        // An origin of its own, which leads nowhere: workers need one.
        view.loadDataWithBaseURL("https://script.invalid/", page, "text/html", "utf-8", null)
    }

    private fun finish(text: String?, error: String?) {
        if (finished) return
        finished = true
        main.removeCallbacks(tooLong)
        view.destroy()
        done(text, error)
    }

    private companion object {
        const val LIMIT_MS = 45_000L
    }
}
