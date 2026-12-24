package io.github.isweat.mixtape.media

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.net.URL
import kotlin.concurrent.thread

private const val CHANNEL = "playback"
private const val NOTIFICATION = 1
private const val ACTION = "io.github.isweat.mixtape.media.ACTION"

/**
 * Keeps the process alive while music plays, and shows the system's media controls: the
 * notification, the lock screen, headsets and cars all go through the media session.
 */
class PlaybackService : Service() {
    private lateinit var session: MediaSession
    private lateinit var audio: AudioManager
    private lateinit var wake: PowerManager.WakeLock
    private lateinit var wifi: WifiManager.WifiLock
    private var focus: AudioFocusRequest? = null
    private var artworkUrl: String? = null
    private var artwork: Bitmap? = null

    // Headphones pulled out: the music must not come out of the speaker.
    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = Bridge.send("pause", null)
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        audio = getSystemService(Context.AUDIO_SERVICE) as AudioManager
        val power = getSystemService(Context.POWER_SERVICE) as PowerManager
        wake = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "mixtape:playback")
        wake.setReferenceCounted(false)
        val network = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
        @Suppress("DEPRECATION")
        wifi = network.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "mixtape:stream")
        wifi.setReferenceCounted(false)
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CHANNEL, "Playback", NotificationManager.IMPORTANCE_LOW)
        )
        session = MediaSession(this, "mixtape")
        session.setCallback(object : MediaSession.Callback() {
            override fun onPlay() = Bridge.send("play", null)
            override fun onPause() = Bridge.send("pause", null)
            override fun onSkipToNext() = Bridge.send("next", null)
            override fun onSkipToPrevious() = Bridge.send("previous", null)
            override fun onSeekTo(pos: Long) = Bridge.send("seek", pos)
        })
        session.isActive = true
        val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(noisy, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            registerReceiver(noisy, filter)
        }
        instance = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // The buttons of the notification come back here.
        intent?.getStringExtra(ACTION)?.let { Bridge.send(it, null) }
        render()
        return START_NOT_STICKY
    }

    fun render() {
        val now = Bridge.now ?: return stopSelf()
        load(now.artwork)
        hold(now.playing)
        session.setMetadata(
            MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, now.title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, now.artist)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, now.durationMs ?: -1)
                .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, artwork)
                .build()
        )
        val state = if (now.playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
        session.setPlaybackState(
            PlaybackState.Builder()
                .setActions(
                    PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
                        PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_SKIP_TO_NEXT or
                        PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO
                )
                .setState(state, now.positionMs, if (now.playing) 1f else 0f)
                .build()
        )
        val built = notification(now)
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTIFICATION, built, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(NOTIFICATION, built)
        }
    }

    private fun notification(now: NowPlayingArgs): Notification {
        val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
            PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE)
        }
        val toggle = if (now.playing) {
            button(2, android.R.drawable.ic_media_pause, "Pause", "pause")
        } else {
            button(3, android.R.drawable.ic_media_play, "Play", "play")
        }
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(now.title)
            .setContentText(now.artist)
            .setLargeIcon(artwork)
            .setContentIntent(open)
            .setOngoing(now.playing)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .addAction(button(1, android.R.drawable.ic_media_previous, "Previous", "previous"))
            .addAction(toggle)
            .addAction(button(4, android.R.drawable.ic_media_next, "Next", "next"))
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(session.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )
            .build()
    }

    private fun button(code: Int, icon: Int, title: String, action: String): Notification.Action {
        val intent = Intent(this, PlaybackService::class.java).putExtra(ACTION, action)
        val pending = PendingIntent.getService(this, code, intent, PendingIntent.FLAG_IMMUTABLE)
        return Notification.Action.Builder(Icon.createWithResource(this, icon), title, pending)
            .build()
    }

    /** Awake and listening to other applications only while something plays. */
    private fun hold(playing: Boolean) {
        if (!playing) {
            if (wake.isHeld) wake.release()
            if (wifi.isHeld) wifi.release()
            return
        }
        if (!wake.isHeld) wake.acquire()
        if (!wifi.isHeld) wifi.acquire()
        if (focus != null) return
        val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
            )
            // A call or another player takes the sound: stop, and let the user resume.
            .setOnAudioFocusChangeListener { change ->
                if (change == AudioManager.AUDIOFOCUS_LOSS ||
                    change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT
                ) {
                    if (change == AudioManager.AUDIOFOCUS_LOSS) focus = null
                    Bridge.send("pause", null)
                }
            }
            .build()
        if (audio.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            focus = request
        }
    }

    private fun load(url: String?) {
        if (url == artworkUrl) return
        artworkUrl = url
        artwork = null
        if (url == null || !url.startsWith("https://")) return
        thread {
            val bitmap = runCatching {
                URL(url).openStream().use { BitmapFactory.decodeStream(it) }
            }.getOrNull() ?: return@thread
            Handler(Looper.getMainLooper()).post {
                if (artworkUrl == url && instance === this) {
                    artwork = bitmap
                    render()
                }
            }
        }
    }

    // Swiped away from the recent applications: the music goes with it.
    override fun onTaskRemoved(rootIntent: Intent?) {
        Bridge.send("pause", null)
        stopSelf()
    }

    override fun onDestroy() {
        instance = null
        unregisterReceiver(noisy)
        hold(false)
        focus?.let { audio.abandonAudioFocusRequest(it) }
        session.release()
        super.onDestroy()
    }

    companion object {
        @Volatile
        var instance: PlaybackService? = null
            private set
    }
}
