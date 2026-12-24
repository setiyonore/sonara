package dev.sonara.media

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.drawable.Icon
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.MediaMetadataRetriever
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import java.net.HttpURLConnection
import java.net.URL
import kotlin.concurrent.thread

/**
 * Menyimpan sesi media selama proses hidup. Semua fungsi dipanggil dari utas
 * utama, kecuali pemuatan sampul.
 */
object PlaybackCenter {
    const val NOTIFICATION_ID = 1
    private const val CHANNEL = "pemutar"
    private const val TAG = "Sonara"
    private const val COVER_SIZE = 512

    var onAction: ((action: String, position: Double?) -> Unit)? = null

    private lateinit var context: Context
    private lateinit var session: MediaSession
    private lateinit var focus: AudioFocusRequest
    private lateinit var wakeLock: PowerManager.WakeLock
    private var wifiLock: WifiManager.WifiLock? = null
    private val main = Handler(Looper.getMainLooper())

    private var state = UpdateArgs()
    private var cover: Bitmap? = null
    private var coverOf: String? = null
    private var hasFocus = false
    private var resumeOnFocus = false
    private var serviceRunning = false

    private val audio get() = context.getSystemService(AudioManager::class.java)
    private val notifications get() = context.getSystemService(NotificationManager::class.java)

    /** Headset dicabut: berhenti, jangan pindah ke pengeras suara. */
    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) = send("pause")
    }

    fun attach(appContext: Context) {
        if (::context.isInitialized) return
        context = appContext
        wakeLock = context.getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "sonara:putar")
            .apply { setReferenceCounted(false) }
        wifiLock = try {
            val mode = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                WifiManager.WIFI_MODE_FULL_LOW_LATENCY
            } else {
                @Suppress("DEPRECATION")
                WifiManager.WIFI_MODE_FULL_HIGH_PERF
            }
            context.applicationContext.getSystemService(WifiManager::class.java)
                ?.createWifiLock(mode, "sonara:wifi")
                ?.apply { setReferenceCounted(false) }
        } catch (e: Exception) {
            Log.d(TAG, "kunci wifi tidak tersedia", e)
            null
        }
        notifications.createNotificationChannel(
            NotificationChannel(
                CHANNEL,
                context.getString(R.string.snd_channel),
                NotificationManager.IMPORTANCE_LOW,
            )
        )
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
        focus = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attributes)
            .setOnAudioFocusChangeListener(::onFocus, main)
            .build()
        session = MediaSession(context, TAG).apply {
            setPlaybackToLocal(attributes)
            setCallback(object : MediaSession.Callback() {
                override fun onPlay() = send("play")
                override fun onPause() = send("pause")
                override fun onSkipToNext() = send("next")
                override fun onSkipToPrevious() = send("previous")
                override fun onStop() = send("stop")
                override fun onSeekTo(pos: Long) = send("seek", pos / 1000.0)
            }, main)
        }
        context.registerReceiver(noisy, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY))
    }

    fun send(action: String, position: Double? = null) {
        // Jeda dari pengguna membatalkan lanjut otomatis setelah telepon selesai.
        if (action != "play") resumeOnFocus = false
        onAction?.invoke(action, position)
    }

    private fun onFocus(change: Int) {
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> {
                hasFocus = false
                send("pause")
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> {
                val wasPlaying = state.playing
                send("pause")
                resumeOnFocus = wasPlaying
            }
            AudioManager.AUDIOFOCUS_GAIN -> {
                hasFocus = true
                if (resumeOnFocus) {
                    resumeOnFocus = false
                    send("play")
                }
            }
        }
    }

    fun update(next: UpdateArgs) {
        state = next
        if (!next.active) {
            close()
            return
        }
        if (next.playing) {
            if (!hasFocus) {
                hasFocus =
                    audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
                if (!hasFocus) {
                    // Misalnya sedang menelepon.
                    send("pause")
                    return
                }
            }
            wakeLock.acquire(6 * 60 * 60 * 1000L)
            try {
                if (wifiLock?.isHeld == false) wifiLock?.acquire()
            } catch (e: Exception) {
                Log.d(TAG, "kunci wifi gagal diaktifkan", e)
            }
        } else {
            if (wakeLock.isHeld) wakeLock.release()
            if (wifiLock?.isHeld == true) wifiLock?.release()
        }
        loadCover(next.artwork)
        session.isActive = true
        publishMetadata()
        session.setPlaybackState(
            PlaybackState.Builder()
                .setActions(
                    PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
                        PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP or
                        PlaybackState.ACTION_SKIP_TO_NEXT or
                        PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SEEK_TO
                )
                .setState(
                    if (next.playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
                    (next.position * 1000).toLong(),
                    if (next.playing) 1f else 0f,
                )
                .build()
        )
        showNotification()
    }

    private fun publishMetadata() {
        val builder = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, state.title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, state.artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, state.album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, (state.duration * 1000).toLong())
        cover?.let { builder.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, it) }
        session.setMetadata(builder.build())
    }

    private fun showNotification() {
        val service = Intent(context, PlaybackService::class.java)
        if (state.playing && !serviceRunning) {
            try {
                context.startForegroundService(service)
                serviceRunning = true
            } catch (e: IllegalStateException) {
                // Android 12+ melarang memulai layanan dari latar belakang.
                Log.w(TAG, "layanan pemutar ditolak sistem", e)
            }
        }
        notifications.notify(NOTIFICATION_ID, notification())
    }

    fun serviceStopped() {
        serviceRunning = false
    }

    fun notification(): Notification {
        val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
        val toggle = if (state.playing) {
            action(R.drawable.snd_pause, R.string.snd_pause, "pause")
        } else {
            action(R.drawable.snd_play, R.string.snd_play, "play")
        }
        return Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.snd_note)
            .setContentTitle(state.title)
            .setContentText(state.artist)
            .setLargeIcon(cover)
            .setOngoing(state.playing)
            .setShowWhen(false)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setContentIntent(
                PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE)
            )
            .addAction(action(R.drawable.snd_previous, R.string.snd_previous, "previous"))
            .addAction(toggle)
            .addAction(action(R.drawable.snd_next, R.string.snd_next, "next"))
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(session.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )
            .build()
    }

    private fun action(icon: Int, label: Int, name: String): Notification.Action {
        val intent = Intent(context, PlaybackService::class.java).setAction(name)
        val pending = PendingIntent.getService(
            context, name.hashCode(), intent, PendingIntent.FLAG_IMMUTABLE
        )
        return Notification.Action.Builder(
            Icon.createWithResource(context, icon), context.getString(label), pending
        ).build()
    }

    private fun close() {
        if (wakeLock.isHeld) wakeLock.release()
        if (wifiLock?.isHeld == true) wifiLock?.release()
        audio.abandonAudioFocusRequest(focus)
        hasFocus = false
        session.isActive = false
        notifications.cancel(NOTIFICATION_ID)
        context.stopService(Intent(context, PlaybackService::class.java))
    }

    private fun loadCover(source: String?) {
        if (source == coverOf) return
        coverOf = source
        cover = null
        if (source == null) return
        thread(name = "sonara-sampul") {
            val loaded = try {
                if (source.startsWith("art:")) localCover(source.removePrefix("art:"))
                else remoteCover(source)
            } catch (e: Exception) {
                Log.d(TAG, "sampul gagal dimuat", e)
                null
            } ?: return@thread
            main.post {
                if (coverOf == source && state.active) {
                    cover = loaded
                    publishMetadata()
                    notifications.notify(NOTIFICATION_ID, notification())
                }
            }
        }
    }

    private fun localCover(path: String): Bitmap? {
        val reader = MediaMetadataRetriever()
        try {
            reader.setDataSource(path)
            return reader.embeddedPicture?.let(::decode)
        } finally {
            reader.release()
        }
    }

    private fun remoteCover(url: String): Bitmap? {
        val connection = URL(url).openConnection() as HttpURLConnection
        connection.connectTimeout = 8000
        connection.readTimeout = 8000
        try {
            return decode(connection.inputStream.use { it.readBytes() })
        } finally {
            connection.disconnect()
        }
    }

    /** Diperkecil supaya muat di batas ukuran pesan antarproses. */
    private fun decode(bytes: ByteArray): Bitmap? {
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
        var sample = 1
        while (minOf(options.outWidth, options.outHeight) / (sample * 2) >= COVER_SIZE) sample *= 2
        options.inJustDecodeBounds = false
        options.inSampleSize = sample
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    }
}
