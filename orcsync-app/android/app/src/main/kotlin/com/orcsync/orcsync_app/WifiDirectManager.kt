package com.orcsync.orcsync_app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.wifi.WifiNetworkSpecifier
import android.net.wifi.p2p.WifiP2pConfig
import android.net.wifi.p2p.WifiP2pInfo
import android.net.wifi.p2p.WifiP2pManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodChannel
import java.net.Inet4Address
import java.net.NetworkInterface

/**
 * Encapsulates Android Wi-Fi Direct ("Direct Link") hosting, joining, process network binding,
 * and clean teardown (ADR-0005 D2).
 *
 * - Host: uses Android 10+ `WifiP2pManager.createGroup(channel, config)` with persistent
 *   `DIRECT-OR-XXXXXXXX` SSID + WPA2 passphrase (falling back to OS-generated group if OEM
 *   rejects custom config).
 * - Joiner: tries `WifiP2pManager.connect(channel, config)` first (zero OS popup, STA+P2P
 *   friendly) with an 8s timeout, then automatically falls back in-app to `WifiNetworkSpecifier`
 *   + `ConnectivityManager.bindProcessToNetwork(network)` so cellular data / VPNs never hijack
 *   Direct Link sockets.
 */
class WifiDirectManager(private val activity: Activity) {
    companion object {
        private const val TAG = "OrcsyncWifiDirect"
        const val REQ_WIFI_DIRECT_PERMISSIONS = 4104
        private const val JOIN_P2P_TIMEOUT_MS = 8_000L
        private const val JOIN_SPECIFIER_TIMEOUT_MS = 15_000L
        private const val P2P_TEARDOWN_SETTLE_MS = 300L
        private const val DEFAULT_GROUP_OWNER_IP = "192.168.49.1"
    }

    private val appContext: Context = activity.applicationContext
    private val mainHandler = Handler(Looper.getMainLooper())
    private val connectivityManager: ConnectivityManager? =
        appContext.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
    private val wifiP2pManager: WifiP2pManager? =
        appContext.getSystemService(Context.WIFI_P2P_SERVICE) as? WifiP2pManager

    private var p2pChannel: WifiP2pManager.Channel? = null
    private var p2pReceiver: BroadcastReceiver? = null
    private var specifierNetworkCallback: ConnectivityManager.NetworkCallback? = null
    private var boundNetwork: Network? = null

    private var eventSink: EventChannel.EventSink? = null
    private var pendingPermissionResult: MethodChannel.Result? = null
    private var pendingJoinResult: MethodChannel.Result? = null
    private var pendingJoinTimeout: Runnable? = null

    @Volatile
    private var state: String = "idle"
    @Volatile
    private var role: String? = null
    @Volatile
    private var currentSsid: String? = null
    @Volatile
    private var currentPassphrase: String? = null
    @Volatile
    private var currentHostIp: String? = null
    @Volatile
    private var currentLocalIp: String? = null
    @Volatile
    private var clientCount: Int = 0
    @Volatile
    private var lastError: String? = null
    @Volatile
    private var hostGroupEstablished: Boolean = false

    val isActive: Boolean
        get() = state == "hosting" || state == "joining" || state == "connected"

    fun setEventSink(sink: EventChannel.EventSink?) {
        eventSink = sink
        if (sink != null) {
            emitState()
        }
    }

    fun hasPermissions(): Boolean {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            appContext.checkSelfPermission(Manifest.permission.NEARBY_WIFI_DEVICES) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            appContext.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) ==
                PackageManager.PERMISSION_GRANTED
        }
    }

    fun requestPermissions(result: MethodChannel.Result) {
        if (hasPermissions()) {
            result.success(true)
            return
        }
        pendingPermissionResult?.success(false)
        pendingPermissionResult = result
        val perms = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            arrayOf(Manifest.permission.NEARBY_WIFI_DEVICES)
        } else {
            arrayOf(Manifest.permission.ACCESS_FINE_LOCATION)
        }
        try {
            activity.requestPermissions(perms, REQ_WIFI_DIRECT_PERMISSIONS)
        } catch (e: Exception) {
            pendingPermissionResult = null
            result.error("PERMISSION_REQUEST_FAILED", e.message, null)
        }
    }

    fun onRequestPermissionsResult(requestCode: Int, grantResults: IntArray): Boolean {
        if (requestCode != REQ_WIFI_DIRECT_PERMISSIONS) return false
        val cb = pendingPermissionResult
        pendingPermissionResult = null
        val granted = hasPermissions() ||
            (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED)
        cb?.success(granted)
        return true
    }

    fun getStateMap(): Map<String, Any?> = mapOf(
        "state" to state,
        "role" to role,
        "ssid" to currentSsid,
        "passphrase" to currentPassphrase,
        "host_ip" to currentHostIp,
        "local_ip" to currentLocalIp,
        "client_count" to clientCount,
        "error" to lastError,
    )

    private fun emitState() {
        val snapshot = getStateMap()
        mainHandler.post {
            try {
                eventSink?.success(snapshot)
            } catch (_: Exception) {
            }
        }
    }

    private fun ensureP2pChannel(): Pair<WifiP2pManager, WifiP2pManager.Channel>? {
        val mgr = wifiP2pManager ?: return null
        if (p2pChannel == null) {
            p2pChannel = mgr.initialize(appContext, Looper.getMainLooper(), null)
        }
        val ch = p2pChannel ?: return null
        return Pair(mgr, ch)
    }

    @SuppressLint("MissingPermission")
    private fun ensureCleanP2pThen(
        mgr: WifiP2pManager,
        ch: WifiP2pManager.Channel,
        onReady: () -> Unit,
    ) {
        mgr.requestGroupInfo(ch) { existingGroup ->
            if (existingGroup == null) {
                onReady()
            } else {
                Log.i(TAG, "Removing existing Wi-Fi Direct group (${existingGroup.networkName}) before starting new operation")
                mgr.removeGroup(ch, object : WifiP2pManager.ActionListener {
                    override fun onSuccess() {
                        mainHandler.postDelayed(onReady, P2P_TEARDOWN_SETTLE_MS)
                    }

                    override fun onFailure(reason: Int) {
                        Log.w(TAG, "removeGroup before new operation returned code=$reason")
                        mainHandler.postDelayed(onReady, P2P_TEARDOWN_SETTLE_MS)
                    }
                })
            }
        }
    }

    @SuppressLint("MissingPermission")
    fun startDirectHost(ssid: String, passphrase: String, result: MethodChannel.Result) {
        if (!hasPermissions()) {
            result.error(
                "PERMISSION_REQUIRED",
                "Nearby Wi-Fi device permission is required to host a Direct Link.",
                null
            )
            return
        }
        val p2p = ensureP2pChannel()
        if (p2p == null) {
            result.error(
                "WIFI_DIRECT_UNAVAILABLE",
                "Wi-Fi Direct is not supported on this device.",
                null
            )
            return
        }

        cancelPendingJoinTimeout()
        unregisterSpecifierCallback(unbindProcess = true)
        unregisterP2pReceiver()

        val (mgr, ch) = p2p
        state = "hosting"
        role = "host"
        currentSsid = ssid
        currentPassphrase = passphrase
        currentHostIp = DEFAULT_GROUP_OWNER_IP
        currentLocalIp = DEFAULT_GROUP_OWNER_IP
        clientCount = 0
        lastError = null
        hostGroupEstablished = false
        emitState()

        ensureCleanP2pThen(mgr, ch) {
            if (role != "host" || !isActive) return@ensureCleanP2pThen
            registerP2pReceiver()
            val onGroupCreated = {
                pollHostGroupInfo(mgr, ch, attemptsRemaining = 12, result = result)
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                val config = try {
                    WifiP2pConfig.Builder()
                        .setNetworkName(ssid)
                        .setPassphrase(passphrase)
                        .build()
                } catch (e: Exception) {
                    Log.w(TAG, "WifiP2pConfig.Builder failed for host: ${e.message}")
                    null
                }
                if (config != null) {
                    Log.i(TAG, "Creating Wi-Fi Direct host group ssid=$ssid")
                    mgr.createGroup(ch, config, object : WifiP2pManager.ActionListener {
                        override fun onSuccess() {
                            Log.i(TAG, "createGroup(config) succeeded")
                            onGroupCreated()
                        }

                        override fun onFailure(reason: Int) {
                            Log.w(TAG, "createGroup(config) failed reason=$reason; trying OS-generated group")
                            // Fallback to OS-generated Wi-Fi Direct group if OEM rejects custom config
                            mgr.createGroup(ch, object : WifiP2pManager.ActionListener {
                                override fun onSuccess() {
                                    Log.i(TAG, "Fallback createGroup() succeeded")
                                    onGroupCreated()
                                }

                                override fun onFailure(fallbackReason: Int) {
                                    handleHostFailure(
                                        "Could not start Wi-Fi Direct group (code $reason / $fallbackReason). Ensure Wi-Fi is enabled.",
                                        result
                                    )
                                }
                            })
                        }
                    })
                    return@ensureCleanP2pThen
                }
            }

            mgr.createGroup(ch, object : WifiP2pManager.ActionListener {
                override fun onSuccess() {
                    onGroupCreated()
                }

                override fun onFailure(reason: Int) {
                    handleHostFailure(
                        "Could not start Wi-Fi Direct group (code $reason). Ensure Wi-Fi is enabled.",
                        result
                    )
                }
            })
        }
    }

    @SuppressLint("MissingPermission")
    private fun pollHostGroupInfo(
        mgr: WifiP2pManager,
        ch: WifiP2pManager.Channel,
        attemptsRemaining: Int,
        result: MethodChannel.Result,
    ) {
        if (role != "host" || !isActive) {
            result.error("CANCELLED", "Direct Link host stopped before group became ready.", null)
            return
        }
        mgr.requestGroupInfo(ch) { group ->
            if (group != null && !group.networkName.isNullOrBlank()) {
                hostGroupEstablished = true
                currentSsid = group.networkName
                if (!group.passphrase.isNullOrBlank()) {
                    currentPassphrase = group.passphrase
                }
                clientCount = group.clientList?.size ?: 0
                mgr.requestConnectionInfo(ch) { info ->
                    val goIp = info?.groupOwnerAddress?.hostAddress
                        ?: findP2pIpv4()
                        ?: DEFAULT_GROUP_OWNER_IP
                    currentHostIp = goIp
                    currentLocalIp = goIp
                    state = if (clientCount > 0) "connected" else "hosting"
                    lastError = null
                    Log.i(TAG, "Host group ready: ssid=$currentSsid hostIp=$goIp clients=$clientCount")
                    emitState()
                    result.success(getStateMap())
                }
            } else if (attemptsRemaining > 1) {
                mainHandler.postDelayed(
                    { pollHostGroupInfo(mgr, ch, attemptsRemaining - 1, result) },
                    250L
                )
            } else {
                val fallbackIp = findP2pIpv4() ?: DEFAULT_GROUP_OWNER_IP
                hostGroupEstablished = true
                currentHostIp = fallbackIp
                currentLocalIp = fallbackIp
                state = "hosting"
                Log.w(TAG, "Host group info poll exhausted; proceeding with fallback hostIp=$fallbackIp")
                emitState()
                result.success(getStateMap())
            }
        }
    }

    private fun handleHostFailure(message: String, result: MethodChannel.Result) {
        teardownInternal(emitDisconnected = false)
        state = "error"
        lastError = message
        emitState()
        result.error("CREATE_GROUP_FAILED", message, null)
    }

    fun stopDirectHost(result: MethodChannel.Result?) {
        teardownInternal(emitDisconnected = true)
        result?.success(true)
    }

    @SuppressLint("MissingPermission")
    fun joinDirectGroup(ssid: String, passphrase: String, result: MethodChannel.Result) {
        cancelPendingJoinTimeout()
        unregisterSpecifierCallback(unbindProcess = true)
        unregisterP2pReceiver()

        state = "joining"
        role = "joiner"
        currentSsid = ssid
        currentPassphrase = passphrase
        currentHostIp = DEFAULT_GROUP_OWNER_IP
        currentLocalIp = null
        clientCount = 0
        lastError = null
        emitState()

        val p2p = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && hasPermissions()) {
            ensureP2pChannel()
        } else {
            null
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && p2p != null) {
            val (mgr, ch) = p2p
            val config = try {
                WifiP2pConfig.Builder()
                    .setNetworkName(ssid)
                    .setPassphrase(passphrase)
                    .build()
            } catch (e: Exception) {
                Log.w(TAG, "WifiP2pConfig.Builder failed for join: ${e.message}")
                null
            }
            if (config != null) {
                pendingJoinResult = result
                ensureCleanP2pThen(mgr, ch) {
                    if (pendingJoinResult !== result || state != "joining") return@ensureCleanP2pThen
                    attemptP2pConnect(mgr, ch, config, ssid, passphrase, result, allowBusyRetry = true)
                }
                return
            }
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            joinViaWifiNetworkSpecifier(ssid, passphrase, result)
        } else {
            teardownInternal(emitDisconnected = false)
            state = "error"
            lastError = "Direct Link requires Android 10 or newer."
            emitState()
            result.error("UNSUPPORTED_ANDROID_VERSION", lastError, null)
        }
    }

    @SuppressLint("MissingPermission")
    private fun attemptP2pConnect(
        mgr: WifiP2pManager,
        ch: WifiP2pManager.Channel,
        config: WifiP2pConfig,
        ssid: String,
        passphrase: String,
        result: MethodChannel.Result,
        allowBusyRetry: Boolean,
    ) {
        registerP2pReceiver()
        cancelPendingJoinTimeout()
        val timeoutRunnable = Runnable {
            if (pendingJoinResult === result && state == "joining") {
                Log.w(TAG, "WifiP2pManager.connect timed out after ${JOIN_P2P_TIMEOUT_MS}ms for ssid=$ssid; falling back to WifiNetworkSpecifier")
                cancelP2pOnly()
                joinViaWifiNetworkSpecifier(ssid, passphrase, result)
            }
        }
        pendingJoinTimeout = timeoutRunnable
        mainHandler.postDelayed(timeoutRunnable, JOIN_P2P_TIMEOUT_MS)

        Log.i(TAG, "Calling WifiP2pManager.connect(config) for ssid=$ssid")
        mgr.connect(ch, config, object : WifiP2pManager.ActionListener {
            override fun onSuccess() {
                Log.i(TAG, "WifiP2pManager.connect(config) accepted; waiting for WIFI_P2P_CONNECTION_CHANGED_ACTION")
            }

            override fun onFailure(reason: Int) {
                Log.w(TAG, "WifiP2pManager.connect(config) failed reason=$reason (allowBusyRetry=$allowBusyRetry)")
                if (pendingJoinResult !== result || state != "joining") return
                if (reason == WifiP2pManager.BUSY && allowBusyRetry) {
                    cancelPendingJoinTimeout()
                    mainHandler.postDelayed(
                        {
                            if (pendingJoinResult === result && state == "joining") {
                                attemptP2pConnect(mgr, ch, config, ssid, passphrase, result, allowBusyRetry = false)
                            }
                        },
                        500L
                    )
                    return
                }
                cancelPendingJoinTimeout()
                cancelP2pOnly()
                joinViaWifiNetworkSpecifier(ssid, passphrase, result)
            }
        })
    }

    private fun joinViaWifiNetworkSpecifier(
        ssid: String,
        passphrase: String,
        result: MethodChannel.Result,
    ) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            completeJoinError(result, "UNSUPPORTED_ANDROID_VERSION", "Direct Link requires Android 10 or newer.")
            return
        }
        val cm = connectivityManager
        if (cm == null) {
            completeJoinError(result, "CONNECTIVITY_UNAVAILABLE", "Android ConnectivityManager is unavailable.")
            return
        }

        pendingJoinResult = result
        unregisterSpecifierCallback(unbindProcess = true)

        val timeoutRunnable = Runnable {
            if (pendingJoinResult === result && state == "joining") {
                unregisterSpecifierCallback(unbindProcess = true)
                completeJoinError(
                    result,
                    "JOIN_TIMEOUT",
                    "Timed out joining Direct Link network '$ssid'. Make sure Host Direct Link is active on the other phone."
                )
            }
        }
        pendingJoinTimeout = timeoutRunnable
        mainHandler.postDelayed(timeoutRunnable, JOIN_SPECIFIER_TIMEOUT_MS)

        val specifier = WifiNetworkSpecifier.Builder()
            .setSsid(ssid)
            .setWpa2Passphrase(passphrase)
            .build()
        val request = NetworkRequest.Builder()
            .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            .setNetworkSpecifier(specifier)
            .build()

        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                mainHandler.post {
                    if (role != "joiner") {
                        try {
                            cm.unregisterNetworkCallback(this)
                        } catch (_: Exception) {
                        }
                        return@post
                    }
                    boundNetwork = network
                    try {
                        cm.bindProcessToNetwork(network)
                    } catch (_: Exception) {
                    }
                    val linkProps = try {
                        cm.getLinkProperties(network)
                    } catch (_: Exception) {
                        null
                    }
                    val localIp = linkProps?.linkAddresses
                        ?.map { it.address }
                        ?.filterIsInstance<Inet4Address>()
                        ?.firstOrNull { !it.isLoopbackAddress }
                        ?.hostAddress
                        ?: findP2pIpv4()
                    val gatewayIp = linkProps?.routes
                        ?.mapNotNull { it.gateway as? Inet4Address }
                        ?.firstOrNull { !it.isAnyLocalAddress && !it.isLoopbackAddress }
                        ?.hostAddress
                        ?: DEFAULT_GROUP_OWNER_IP

                    Log.i(TAG, "WifiNetworkSpecifier connected: localIp=$localIp hostIp=$gatewayIp")
                    currentHostIp = gatewayIp
                    currentLocalIp = localIp
                    state = "connected"
                    lastError = null
                    cancelPendingJoinTimeout()
                    emitState()
                    val cb = pendingJoinResult
                    pendingJoinResult = null
                    cb?.success(getStateMap())
                }
            }

            override fun onUnavailable() {
                mainHandler.post {
                    Log.w(TAG, "WifiNetworkSpecifier onUnavailable for ssid=$ssid")
                    unregisterSpecifierCallback(unbindProcess = true)
                    if (pendingJoinResult === result) {
                        completeJoinError(
                            result,
                            "JOIN_UNAVAILABLE",
                            "Could not join Direct Link network '$ssid'."
                        )
                    }
                }
            }

            override fun onLost(network: Network) {
                mainHandler.post {
                    if (boundNetwork == network) {
                        Log.i(TAG, "WifiNetworkSpecifier network lost")
                        try {
                            cm.bindProcessToNetwork(null)
                        } catch (_: Exception) {
                        }
                        boundNetwork = null
                        if (isActive && role == "joiner") {
                            teardownInternal(emitDisconnected = true)
                        }
                    }
                }
            }
        }

        specifierNetworkCallback = callback
        try {
            Log.i(TAG, "Requesting network via WifiNetworkSpecifier for ssid=$ssid")
            cm.requestNetwork(request, callback)
        } catch (e: Exception) {
            Log.w(TAG, "WifiNetworkSpecifier requestNetwork threw: ${e.message}")
            unregisterSpecifierCallback(unbindProcess = true)
            completeJoinError(result, "JOIN_FAILED", e.message ?: "Failed to request Direct Link network.")
        }
    }

    private fun completeJoinError(result: MethodChannel.Result, code: String, message: String) {
        cancelPendingJoinTimeout()
        val cb = pendingJoinResult
        pendingJoinResult = null
        teardownInternal(emitDisconnected = false)
        state = "error"
        lastError = message
        emitState()
        (cb ?: result).error(code, message, null)
    }

    fun leaveDirectGroup(result: MethodChannel.Result?) {
        teardownInternal(emitDisconnected = true)
        result?.success(true)
    }

    fun stopAll(result: MethodChannel.Result?) {
        teardownInternal(emitDisconnected = true)
        result?.success(true)
    }

    fun dispose() {
        teardownInternal(emitDisconnected = false)
        eventSink = null
    }

    private fun cancelPendingJoinTimeout() {
        pendingJoinTimeout?.let { mainHandler.removeCallbacks(it) }
        pendingJoinTimeout = null
    }

    @SuppressLint("MissingPermission")
    private fun cancelP2pOnly() {
        unregisterP2pReceiver()
        val mgr = wifiP2pManager
        val ch = p2pChannel
        if (mgr != null && ch != null) {
            try {
                mgr.cancelConnect(ch, null)
            } catch (_: Exception) {
            }
            try {
                mgr.removeGroup(ch, null)
            } catch (_: Exception) {
            }
        }
    }

    private fun unregisterSpecifierCallback(unbindProcess: Boolean) {
        val cm = connectivityManager
        specifierNetworkCallback?.let { cb ->
            try {
                cm?.unregisterNetworkCallback(cb)
            } catch (_: Exception) {
            }
        }
        specifierNetworkCallback = null
        if (unbindProcess) {
            try {
                cm?.bindProcessToNetwork(null)
            } catch (_: Exception) {
            }
            boundNetwork = null
        }
    }

    private fun teardownInternal(emitDisconnected: Boolean) {
        val wasActive = isActive
        cancelPendingJoinTimeout()
        pendingJoinResult?.let { cb ->
            pendingJoinResult = null
            cb.error("CANCELLED", "Direct Link cancelled.", null)
        }
        unregisterSpecifierCallback(unbindProcess = true)
        cancelP2pOnly()

        role = null
        currentSsid = null
        currentPassphrase = null
        currentHostIp = null
        currentLocalIp = null
        clientCount = 0
        lastError = null
        hostGroupEstablished = false
        state = if (emitDisconnected && wasActive) "disconnected" else "idle"
        if (emitDisconnected && wasActive) {
            emitState()
            state = "idle"
        }
    }

    private fun registerP2pReceiver() {
        if (p2pReceiver != null) return
        val receiver = object : BroadcastReceiver() {
            @SuppressLint("MissingPermission")
            override fun onReceive(context: Context?, intent: Intent?) {
                if (intent?.action != WifiP2pManager.WIFI_P2P_CONNECTION_CHANGED_ACTION) return
                val mgr = wifiP2pManager ?: return
                val ch = p2pChannel ?: return
                mgr.requestConnectionInfo(ch) { info: WifiP2pInfo? ->
                    if (info == null) return@requestConnectionInfo
                    Log.i(
                        TAG,
                        "P2P connection changed: role=$role groupFormed=${info.groupFormed} isGroupOwner=${info.isGroupOwner} goIp=${info.groupOwnerAddress?.hostAddress}"
                    )
                    if (role == "host") {
                        mgr.requestGroupInfo(ch) { group ->
                            if (role != "host") return@requestGroupInfo
                            if (group == null && !info.groupFormed) {
                                // Ignore sticky/pre-formation broadcasts while createGroup() is still starting up.
                                if (hostGroupEstablished) {
                                    Log.i(TAG, "Host group closed externally; tearing down")
                                    teardownInternal(emitDisconnected = true)
                                }
                                return@requestGroupInfo
                            }
                            if (info.groupFormed || group != null) {
                                hostGroupEstablished = true
                            }
                            if (group != null) {
                                currentSsid = group.networkName ?: currentSsid
                                currentPassphrase = group.passphrase ?: currentPassphrase
                                clientCount = group.clientList?.size ?: 0
                            }
                            currentHostIp = info.groupOwnerAddress?.hostAddress
                                ?: findP2pIpv4()
                                ?: DEFAULT_GROUP_OWNER_IP
                            currentLocalIp = currentHostIp
                            state = if (clientCount > 0) "connected" else "hosting"
                            emitState()
                        }
                    } else if (role == "joiner") {
                        if (info.groupFormed) {
                            cancelPendingJoinTimeout()
                            currentHostIp = info.groupOwnerAddress?.hostAddress
                                ?: DEFAULT_GROUP_OWNER_IP
                            currentLocalIp = findP2pIpv4()
                            state = "connected"
                            lastError = null
                            emitState()
                            val cb = pendingJoinResult
                            pendingJoinResult = null
                            cb?.success(getStateMap())
                        } else if (state == "connected") {
                            teardownInternal(emitDisconnected = true)
                        }
                    }
                }
            }
        }
        val filter = IntentFilter().apply {
            addAction(WifiP2pManager.WIFI_P2P_CONNECTION_CHANGED_ACTION)
            addAction(WifiP2pManager.WIFI_P2P_THIS_DEVICE_CHANGED_ACTION)
        }
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                appContext.registerReceiver(receiver, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("DEPRECATION")
                appContext.registerReceiver(receiver, filter)
            }
            p2pReceiver = receiver
        } catch (_: Exception) {
        }
    }

    private fun unregisterP2pReceiver() {
        p2pReceiver?.let { r ->
            try {
                appContext.unregisterReceiver(r)
            } catch (_: Exception) {
            }
        }
        p2pReceiver = null
    }

    private fun findP2pIpv4(): String? {
        return try {
            val interfaces = NetworkInterface.getNetworkInterfaces() ?: return null
            while (interfaces.hasMoreElements()) {
                val iface = interfaces.nextElement()
                if (!iface.isUp || iface.isLoopback) continue
                val name = iface.name?.lowercase() ?: continue
                if (!name.startsWith("p2p")) continue
                val addrs = iface.inetAddresses
                while (addrs.hasMoreElements()) {
                    val addr = addrs.nextElement()
                    if (addr is Inet4Address && !addr.isLoopbackAddress) {
                        return addr.hostAddress
                    }
                }
            }
            null
        } catch (_: Exception) {
            null
        }
    }
}
