package io.github.isweat.mixtape.media

import android.annotation.SuppressLint
import android.app.Activity
import android.app.Dialog
import android.graphics.Bitmap
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient

/**
 * A web page over the whole application, for a sign-in. It closes by itself once back on
 * `site` with a session, and answers its cookies; closed by the user, it answers null.
 * Nothing of the visit is kept: the application keeps what it needs in the keystore.
 */
object SignInScreen {
    @SuppressLint("SetJavaScriptEnabled")
    fun show(activity: Activity, url: String, site: String, done: (String?) -> Unit) {
        val cookies = CookieManager.getInstance()
        val dialog = Dialog(activity, android.R.style.Theme_DeviceDefault_NoActionBar)
        val view = WebView(activity)
        var answer: String? = null
        view.settings.javaScriptEnabled = true
        view.settings.domStorageEnabled = true
        cookies.setAcceptThirdPartyCookies(view, true)
        view.webViewClient = object : WebViewClient() {
            private fun check(current: String?) {
                if (answer != null || current?.startsWith(site) != true) return
                val header = cookies.getCookie(site) ?: return
                if (header.split(';').none { it.trim().startsWith("SAPISID=") }) return
                answer = header
                dialog.dismiss()
            }

            override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) =
                check(url)

            override fun onPageFinished(view: WebView, url: String?) = check(url)
        }
        dialog.setContentView(view)
        dialog.setOnKeyListener { _, key, event ->
            val back = key == android.view.KeyEvent.KEYCODE_BACK &&
                event.action == android.view.KeyEvent.ACTION_UP
            if (back && view.canGoBack()) {
                view.goBack()
                true
            } else {
                false
            }
        }
        dialog.setOnDismissListener {
            view.destroy()
            cookies.removeAllCookies(null)
            WebStorage.getInstance().deleteAllData()
            done(answer)
        }
        dialog.show()
        view.loadUrl(url)
    }
}
