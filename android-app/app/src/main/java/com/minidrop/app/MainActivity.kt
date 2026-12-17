package com.minidrop.app

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat
import androidx.lifecycle.lifecycleScope
import com.minidrop.app.data.FileOpener
import com.minidrop.app.data.LocalOutboxStore
import com.minidrop.app.network.LanDiscovery
import com.minidrop.app.network.PeerEndpoint
import com.minidrop.app.network.SyncClient
import com.minidrop.app.ui.ConnectionState
import com.minidrop.app.ui.MiniDropScreen
import com.minidrop.app.ui.theme.ShadcnTheme
import com.minidrop.app.ui.theme.ThemeMode
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private lateinit var store: LocalOutboxStore
    private lateinit var discovery: LanDiscovery
    private lateinit var syncClient: SyncClient
    private var foregroundSyncJob: Job? = null

    private var statusText by mutableStateOf("待同步")
    private var connectionState by mutableStateOf(ConnectionState.IDLE)
    private var isSyncing by mutableStateOf(false)
    private var themeMode by mutableStateOf(ThemeMode.DARK)

    private val pickFilesLauncher = registerForActivityResult(
        ActivityResultContracts.OpenMultipleDocuments()
    ) { uris ->
        if (uris.isNotEmpty()) {
            enqueueAndSyncUris(uris)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        val prefs = getSharedPreferences("minidrop_prefs", Context.MODE_PRIVATE)
        themeMode = ThemeMode.fromKey(prefs.getString("theme_mode", ThemeMode.DARK.key))

        store = LocalOutboxStore(applicationContext)
        discovery = LanDiscovery(applicationContext)
        syncClient = SyncClient(store)

        handleShareIntent(intent)

        setContent {
            val items by store.items.collectAsState()
            val systemDark = isSystemInDarkTheme()
            val isDark = when (themeMode) {
                ThemeMode.DARK -> true
                ThemeMode.LIGHT -> false
                ThemeMode.SYSTEM -> systemDark
            }
            val view = LocalView.current
            if (!view.isInEditMode) {
                SideEffect {
                    val insetsController = WindowCompat.getInsetsController(window, view)
                    insetsController.isAppearanceLightStatusBars = !isDark
                    insetsController.isAppearanceLightNavigationBars = !isDark
                }
            }

            ShadcnTheme(darkTheme = isDark) {
                MiniDropScreen(
                    items = items,
                    statusText = statusText,
                    connectionState = connectionState,
                    isSyncing = isSyncing,
                    savedHost = discovery.getSavedHost(),
                    savedPort = discovery.getSavedPort(),
                    savedPin = discovery.getSavedPin(),
                    themeMode = themeMode,
                    onThemeModeChange = { nextMode ->
                        themeMode = nextMode
                        prefs.edit().putString("theme_mode", nextMode.key).apply()
                    },
                    onSendText = { txt ->
                        lifecycleScope.launch {
                            store.enqueueText(txt)
                            triggerSync()
                        }
                    },
                    onPickFiles = {
                        pickFilesLauncher.launch(arrayOf("*/*"))
                    },
                    onSyncNow = {
                        triggerSync()
                    },
                    onSaveEndpoint = { host, port, pin ->
                        discovery.saveEndpoint(host, port, pin)
                        triggerSync()
                    },
                    onOpenFile = { item ->
                        FileOpener.openFile(this, item).onFailure { err ->
                            Toast.makeText(
                                this,
                                err.message ?: "无法打开文件",
                                Toast.LENGTH_SHORT
                            ).show()
                        }
                    },
                    onShareFile = { item ->
                        FileOpener.shareFile(this, item).onFailure { err ->
                            Toast.makeText(
                                this,
                                err.message ?: "无法分享文件",
                                Toast.LENGTH_SHORT
                            ).show()
                        }
                    },
                    onDeleteItem = { id ->
                        lifecycleScope.launch {
                            store.deleteItem(id)
                        }
                    },
                    onClearHistory = {
                        lifecycleScope.launch {
                            store.clearHistory()
                        }
                    }
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleShareIntent(intent)
    }

    override fun onResume() {
        super.onResume()
        foregroundSyncJob?.cancel()
        foregroundSyncJob = lifecycleScope.launch {
            triggerSync(silent = false)
            while (isActive) {
                delay(10_000)
                triggerSync(silent = true)
            }
        }
    }

    override fun onPause() {
        super.onPause()
        foregroundSyncJob?.cancel()
        foregroundSyncJob = null
    }

    private fun handleShareIntent(intent: Intent?) {
        if (intent == null) return
        when (intent.action) {
            Intent.ACTION_SEND -> {
                val streamUri = getParcelableUri(intent, Intent.EXTRA_STREAM)
                val sharedText = intent.getStringExtra(Intent.EXTRA_TEXT)
                if (streamUri != null) {
                    enqueueAndSyncUris(listOf(streamUri))
                } else if (!sharedText.isNullOrBlank()) {
                    lifecycleScope.launch {
                        store.enqueueText(sharedText)
                        triggerSync()
                    }
                }
            }

            Intent.ACTION_SEND_MULTIPLE -> {
                val uris = getParcelableUriList(intent, Intent.EXTRA_STREAM)
                if (uris.isNotEmpty()) {
                    enqueueAndSyncUris(uris)
                }
            }
        }
    }

    private fun enqueueAndSyncUris(uris: List<Uri>) {
        lifecycleScope.launch {
            statusText = "正在加入离线队列 (${uris.size})..."
            for (uri in uris) {
                runCatching { store.enqueueUriFile(uri) }
            }
            triggerSync()
        }
    }

    private fun triggerSync(silent: Boolean = false) {
        if (isSyncing) return
        lifecycleScope.launch {
            val pin = discovery.getSavedPin()
            if (pin.isBlank()) {
                connectionState = ConnectionState.IDLE
                statusText = "请点右上角设置输入电脑端 PIN 码"
                return@launch
            }

            isSyncing = true
            connectionState = ConnectionState.SYNCING
            if (!silent) {
                statusText = "正在发现电脑..."
            }
            val discovered = discovery.discoverOnce()
            val targetHost = discovered?.host ?: discovery.getSavedHost()
            val targetPort = discovered?.port ?: discovery.getSavedPort()

            if (targetHost.isBlank()) {
                isSyncing = false
                connectionState = ConnectionState.OFFLINE
                statusText = "未发现电脑（离线队列已保存）"
                return@launch
            }

            val endpoint = PeerEndpoint(
                host = targetHost,
                port = targetPort,
                deviceName = discovered?.deviceName ?: targetHost,
                pin = pin
            )
            if (!silent) {
                statusText = "正在与 ${endpoint.deviceName} 同步..."
            }
            val res = syncClient.syncWithPeer(endpoint) { msg ->
                runOnUiThread { statusText = msg }
            }
            isSyncing = false
            res.fold(
                onSuccess = {
                    discovery.saveEndpoint(endpoint.host, endpoint.port, pin)
                    connectionState = ConnectionState.CONNECTED
                    statusText = "已连接 ${it.peerName} (收 ${it.pulledCount} / 发 ${it.pushedCount})"
                },
                onFailure = { err ->
                    connectionState = ConnectionState.OFFLINE
                    statusText = "离线等待中 (${err.message ?: "无法连接电脑"})"
                }
            )
        }
    }

    @Suppress("DEPRECATION")
    private fun getParcelableUri(intent: Intent, key: String): Uri? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(key, Uri::class.java)
        } else {
            intent.getParcelableExtra(key)
        }
    }

    @Suppress("DEPRECATION")
    private fun getParcelableUriList(intent: Intent, key: String): List<Uri> {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableArrayListExtra(key, Uri::class.java) ?: emptyList()
        } else {
            intent.getParcelableArrayListExtra<Uri>(key) ?: emptyList()
        }
    }
}
