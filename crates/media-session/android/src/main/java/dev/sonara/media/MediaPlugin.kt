package dev.sonara.media

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.webkit.WebView
import androidx.core.content.FileProvider
import java.io.File
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class ListenArgs {
    lateinit var handler: Channel
}

@InvokeArg
class OpenUrlArgs {
    var url: String = ""
}

@InvokeArg
class InstallApkArgs {
    var path: String = ""
}

@InvokeArg
class UpdateArgs {
    var active: Boolean = false
    var playing: Boolean = false
    var title: String = ""
    var artist: String = ""
    var album: String = ""
    var artwork: String? = null
    var position: Double = 0.0
    var duration: Double = 0.0
}

@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.READ_MEDIA_AUDIO], alias = "audio"),
        Permission(strings = [Manifest.permission.READ_EXTERNAL_STORAGE], alias = "storage"),
        Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications"),
    ]
)
class MediaPlugin(private val activity: Activity) : Plugin(activity) {
    private val audioAlias =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) "audio" else "storage"
    private var askedNotifications = false

    override fun load(webView: WebView) {
        super.load(webView)
        PlaybackCenter.attach(activity.applicationContext)
    }

    @Command
    fun listen(invoke: Invoke) {
        val handler = invoke.parseArgs(ListenArgs::class.java).handler
        PlaybackCenter.onAction = { action, position ->
            val data = JSObject()
            data.put("action", action)
            if (position != null) data.put("position", position)
            handler.send(data)
        }
        invoke.resolve()
    }

    @Command
    fun update(invoke: Invoke) {
        val args = invoke.parseArgs(UpdateArgs::class.java)
        activity.runOnUiThread { PlaybackCenter.update(args) }
        // Izin notifikasi baru diminta saat pertama kali ada yang diputar.
        if (args.playing && !askedNotifications &&
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            getPermissionState("notifications") != PermissionState.GRANTED
        ) {
            askedNotifications = true
            requestPermissionForAlias("notifications", invoke, "notificationsAnswered")
            return
        }
        invoke.resolve()
    }

    @PermissionCallback
    fun notificationsAnswered(invoke: Invoke) {
        invoke.resolve()
    }

    @Command
    fun openUrl(invoke: Invoke) {
        val url = invoke.parseArgs(OpenUrlArgs::class.java).url
        if (!url.startsWith("https://")) {
            invoke.reject("tautan harus memakai HTTPS")
            return
        }
        try {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(intent)
            invoke.resolve()
        } catch (e: Exception) {
            invoke.reject(e.message ?: "gagal membuka tautan")
        }
    }

    @Command
    fun installApk(invoke: Invoke) {
        val path = invoke.parseArgs(InstallApkArgs::class.java).path
        val file = File(path)
        if (!file.exists()) {
            invoke.reject("berkas APK tidak ditemukan")
            return
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                !activity.packageManager.canRequestPackageInstalls()
            ) {
                val settings = Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${activity.packageName}"),
                ).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                activity.startActivity(settings)
                val data = JSObject()
                data.put("launched", false)
                invoke.resolve(data)
                return
            }
            val uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.fileprovider",
                file,
            )
            val intent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, "application/vnd.android.package-archive")
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            activity.startActivity(intent)
            val data = JSObject()
            data.put("launched", true)
            invoke.resolve(data)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "gagal membuka pemasang APK")
        }
    }

    @Command
    fun requestAudioAccess(invoke: Invoke) {
        if (getPermissionState(audioAlias) == PermissionState.GRANTED) {
            answer(invoke, true)
        } else {
            requestPermissionForAlias(audioAlias, invoke, "audioAnswered")
        }
    }

    @PermissionCallback
    fun audioAnswered(invoke: Invoke) {
        answer(invoke, getPermissionState(audioAlias) == PermissionState.GRANTED)
    }

    private fun answer(invoke: Invoke, granted: Boolean) {
        val data = JSObject()
        data.put("granted", granted)
        invoke.resolve(data)
    }
}
