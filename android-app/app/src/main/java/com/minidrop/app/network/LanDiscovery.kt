package com.minidrop.app.network

import android.content.Context
import com.minidrop.app.model.DiscoveryBeacon
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress

data class PeerEndpoint(
    val host: String,
    val port: Int,
    val deviceName: String,
    val pin: String
) {
    val baseUrl: String get() = "http://$host:$port"
}

class LanDiscovery(context: Context) {
    private val prefs = context.getSharedPreferences("minidrop_prefs", Context.MODE_PRIVATE)
    private val json = Json { ignoreUnknownKeys = true }

    fun getSavedHost(): String = prefs.getString("pc_host", "") ?: ""
    fun getSavedPort(): Int = prefs.getInt("pc_port", 7878)
    fun getSavedPin(): String = prefs.getString("pc_pin", "") ?: ""

    fun saveEndpoint(host: String, port: Int, pin: String) {
        prefs.edit()
            .putString("pc_host", host.trim())
            .putInt("pc_port", port)
            .putString("pc_pin", pin.trim())
            .apply()
    }

    suspend fun discoverOnce(discoveryPort: Int = 45878, timeoutMs: Int = 1500): PeerEndpoint? =
        withContext(Dispatchers.IO) {
            runCatching {
                DatagramSocket().use { socket ->
                    socket.broadcast = true
                    socket.soTimeout = timeoutMs

                    val probe = "MINIDROP_DISCOVER".toByteArray(Charsets.UTF_8)
                    val packet = DatagramPacket(
                        probe,
                        probe.size,
                        InetAddress.getByName("255.255.255.255"),
                        discoveryPort
                    )
                    socket.send(packet)

                    val buf = ByteArray(2048)
                    val resp = DatagramPacket(buf, buf.size)
                    socket.receive(resp)
                    val text = String(resp.data, 0, resp.length, Charsets.UTF_8)
                    val beacon = json.decodeFromString<DiscoveryBeacon>(text)
                    if (beacon.magic == "MINIDROP_V1" || beacon.magic == "LANDROP_V1") {
                        PeerEndpoint(
                            host = resp.address.hostAddress ?: return@use null,
                            port = beacon.httpPort,
                            deviceName = beacon.deviceName,
                            pin = getSavedPin()
                        )
                    } else {
                        null
                    }
                }
            }.getOrNull()
        }
}
