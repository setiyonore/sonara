package dev.sonara.media

import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder

/** Menahan proses tetap hidup selama musik berjalan. Suaranya dari mesin Rust. */
class PlaybackService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val action = intent?.action
        if (action != null) {
            PlaybackCenter.send(action)
            return START_NOT_STICKY
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                PlaybackCenter.NOTIFICATION_ID,
                PlaybackCenter.notification(),
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
            )
        } else {
            startForeground(PlaybackCenter.NOTIFICATION_ID, PlaybackCenter.notification())
        }
        return START_NOT_STICKY
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Aplikasi digeser dari daftar terakhir: jendelanya hilang, jadi berhenti.
        PlaybackCenter.send("pause")
        stopSelf()
    }

    override fun onDestroy() {
        PlaybackCenter.serviceStopped()
        super.onDestroy()
    }
}
