package io.github.isweat.mixtape.media

import android.app.Activity
import android.content.Intent
import android.webkit.WebView
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class RegisterArgs {
    lateinit var channel: Channel
}

@InvokeArg
class SignInArgs {
    lateinit var url: String
    lateinit var site: String
}

@InvokeArg
class RunScriptArgs {
    lateinit var page: String
    lateinit var script: String
    lateinit var input: String
}

@InvokeArg
class NowPlayingArgs {
    var title: String = ""
    var artist: String = ""
    var artwork: String? = null
    var playing: Boolean = false
    var positionMs: Long = 0
    var durationMs: Long? = null
}

/** What Rust calls; the work is done by [PlaybackService]. */
@TauriPlugin
class MediaPlugin(private val activity: Activity) : Plugin(activity) {
    override fun load(webView: WebView) {
        webView.post {
            SafeArea.follow(webView)
            // Those of the web view itself, drawn by Android: the styles cannot reach them.
            webView.isVerticalScrollBarEnabled = false
            webView.isHorizontalScrollBarEnabled = false
        }
    }

    @Command
    fun register(invoke: Invoke) {
        val channel = invoke.parseArgs(RegisterArgs::class.java).channel
        Bridge.send = { action, positionMs ->
            val message = JSObject()
            message.put("action", action)
            if (positionMs != null) message.put("positionMs", positionMs)
            channel.send(message)
        }
        invoke.resolve()
    }

    @Command
    fun signIn(invoke: Invoke) {
        val args = invoke.parseArgs(SignInArgs::class.java)
        activity.runOnUiThread {
            SignInScreen.show(activity, args.url, args.site) { cookies ->
                val answer = JSObject()
                if (cookies != null) answer.put("cookies", cookies)
                invoke.resolve(answer)
            }
        }
    }

    @Command
    fun runScript(invoke: Invoke) {
        val args = invoke.parseArgs(RunScriptArgs::class.java)
        activity.runOnUiThread {
            try {
                ScriptPage(activity, args.page, args.script, args.input) { text, error ->
                    if (text != null) {
                        val answer = JSObject()
                        answer.put("text", text)
                        invoke.resolve(answer)
                    } else {
                        invoke.reject(error)
                    }
                }.start()
            } catch (missing: RuntimeException) {
                // The system's web view is being updated, or was removed.
                invoke.reject(missing.message)
            }
        }
    }

    @Command
    fun update(invoke: Invoke) {
        Bridge.now = invoke.parseArgs(NowPlayingArgs::class.java)
        val running = PlaybackService.instance
        if (running != null) {
            activity.runOnUiThread { running.render() }
        } else if (Bridge.now?.playing == true) {
            // A foreground service may only be started while the application is in front,
            // which it is when the first track is chosen.
            try {
                activity.startForegroundService(Intent(activity, PlaybackService::class.java))
            } catch (refused: IllegalStateException) {
                invoke.reject(refused.message)
                return
            }
        }
        invoke.resolve()
    }

    @Command
    fun clear(invoke: Invoke) {
        Bridge.now = null
        activity.stopService(Intent(activity, PlaybackService::class.java))
        invoke.resolve()
    }
}

/** Shared by the plugin and the service, which the system creates on its own. */
object Bridge {
    @Volatile var now: NowPlayingArgs? = null
    @Volatile var send: (String, Long?) -> Unit = { _, _ -> }
}
