package com.orcsync.orcsync_app

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.provider.Settings
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean

class MainActivity : FlutterActivity() {
    companion object {
        private const val CHANNEL = "com.orcsync.app/platform"
        private const val NETWORK_EVENTS_CHANNEL = "com.orcsync.app/network_events"
        private const val SOURCE_HINTS_EVENTS_CHANNEL = "com.orcsync.app/source_hints"
        private const val WIFI_DIRECT_CHANNEL = "com.orcsync.app/wifi_direct"
        private const val WIFI_DIRECT_EVENTS_CHANNEL = "com.orcsync.app/wifi_direct_events"
        private const val REQ_PICK_SAF_FOLDER = 4101
        private const val REQ_CREATE_LOG_DOC = 4102
        private const val REQ_POST_NOTIFICATIONS = 4103
        private const val REQ_EXPORT_BACKUP_DOC = 4104
        private const val REQ_IMPORT_BACKUP_DOC = 4105
        private const val REQ_PICK_SAF_FILES = 4106

        @Volatile
        private var sharedSafBridge: SafBridgeServer? = null

        private fun getOrStartSafBridge(appContext: Context): SafBridgeServer {
            return sharedSafBridge ?: synchronized(this) {
                sharedSafBridge ?: SafBridgeServer(appContext.applicationContext).also {
                    sharedSafBridge = it
                }
            }
        }
    }

    private var pendingSafResult: MethodChannel.Result? = null
    private var pendingSafWritable: Boolean = false
    private var pendingExportResult: MethodChannel.Result? = null
    private var pendingExportContent: String? = null
    private var pendingBackupExportResult: MethodChannel.Result? = null
    private var pendingBackupExportContent: String? = null
    private var pendingBackupImportResult: MethodChannel.Result? = null
    private var pendingSafFilesResult: MethodChannel.Result? = null
    private var multicastLock: WifiManager.MulticastLock? = null
    private val lanCallbacks = mutableListOf<ConnectivityManager.NetworkCallback>()
    private val activeLanNetworks = ConcurrentHashMap.newKeySet<Network>()
    private var wifiDirectManager: WifiDirectManager? = null
    private var sourceChangeObserver: SourceChangeObserver? = null
    private val mainHandler = Handler(Looper.getMainLooper())

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        getOrStartSafBridge(applicationContext)
        val directMgr = wifiDirectManager ?: WifiDirectManager(this).also {
            wifiDirectManager = it
        }
        val sourceObs = sourceChangeObserver ?: SourceChangeObserver(applicationContext).also {
            sourceChangeObserver = it
        }

        EventChannel(flutterEngine.dartExecutor.binaryMessenger, SOURCE_HINTS_EVENTS_CHANNEL)
            .setStreamHandler(object : EventChannel.StreamHandler {
                override fun onListen(arguments: Any?, events: EventChannel.EventSink?) {
                    sourceObs.setEventSink(events)
                }

                override fun onCancel(arguments: Any?) {
                    sourceObs.setEventSink(null)
                }
            })

        EventChannel(flutterEngine.dartExecutor.binaryMessenger, WIFI_DIRECT_EVENTS_CHANNEL)
            .setStreamHandler(object : EventChannel.StreamHandler {
                override fun onListen(arguments: Any?, events: EventChannel.EventSink?) {
                    directMgr.setEventSink(events)
                }

                override fun onCancel(arguments: Any?) {
                    directMgr.setEventSink(null)
                }
            })

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, WIFI_DIRECT_CHANNEL)
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "hasPermissions" -> result.success(directMgr.hasPermissions())
                    "requestPermissions" -> directMgr.requestPermissions(result)
                    "startDirectHost" -> {
                        val ssid = call.argument<String>("ssid") ?: ""
                        val passphrase = call.argument<String>("passphrase") ?: ""
                        if (ssid.isBlank() || passphrase.length < 8) {
                            result.error("INVALID_ARGS", "Valid Direct Link SSID and passphrase required.", null)
                        } else {
                            directMgr.startDirectHost(ssid, passphrase, result)
                        }
                    }
                    "stopDirectHost" -> directMgr.stopDirectHost(result)
                    "joinDirectGroup" -> {
                        val ssid = call.argument<String>("ssid") ?: ""
                        val passphrase = call.argument<String>("passphrase") ?: ""
                        if (ssid.isBlank() || passphrase.length < 8) {
                            result.error("INVALID_ARGS", "Valid Direct Link SSID and passphrase required.", null)
                        } else {
                            directMgr.joinDirectGroup(ssid, passphrase, result)
                        }
                    }
                    "leaveDirectGroup" -> directMgr.leaveDirectGroup(result)
                    "stopAll" -> directMgr.stopAll(result)
                    "getState" -> result.success(directMgr.getStateMap())
                    else -> result.notImplemented()
                }
            }

        EventChannel(flutterEngine.dartExecutor.binaryMessenger, NETWORK_EVENTS_CHANNEL)
            .setStreamHandler(object : EventChannel.StreamHandler {
                override fun onListen(arguments: Any?, events: EventChannel.EventSink?) {
                    unregisterWifiCallback()
                    if (events == null) return
                    val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
                        ?: return
                    val sawInitialCallback = AtomicBoolean(false)
                    val currentlyOnLan = isCurrentlyOnLan(cm)
                    // Register separate callbacks for Wi-Fi and Ethernet because Android's
                    // NetworkRequest.Builder().addTransportType(...) ANDs multiple transports.
                    for (transport in listOf(
                        NetworkCapabilities.TRANSPORT_WIFI,
                        NetworkCapabilities.TRANSPORT_ETHERNET,
                    )) {
                        val cb = object : ConnectivityManager.NetworkCallback() {
                            override fun onAvailable(network: Network) {
                                val wasEmpty = activeLanNetworks.isEmpty()
                                activeLanNetworks.add(network)
                                // Avoid double-triggering on app launch when already connected to LAN;
                                // startup discovery already runs once on initialize().
                                if (currentlyOnLan && sawInitialCallback.compareAndSet(false, true)) {
                                    return
                                }
                                sawInitialCallback.set(true)
                                if (wasEmpty) {
                                    mainHandler.post {
                                        try {
                                            events.success("wifi_connected")
                                        } catch (_: Exception) {
                                        }
                                    }
                                }
                            }

                            override fun onLost(network: Network) {
                                sawInitialCallback.set(true)
                                activeLanNetworks.remove(network)
                                // Only report loss when neither Wi-Fi nor Ethernet remains connected.
                                if (activeLanNetworks.isNotEmpty()) {
                                    return
                                }
                                // Suppress regular LAN loss cancellation while Direct Link is active (ADR-0005 D2).
                                if (wifiDirectManager?.isActive == true) {
                                    return
                                }
                                mainHandler.post {
                                    try {
                                        events.success("wifi_lost")
                                    } catch (_: Exception) {
                                    }
                                }
                            }
                        }
                        val req = NetworkRequest.Builder()
                            .addTransportType(transport)
                            .build()
                        try {
                            cm.registerNetworkCallback(req, cb)
                            lanCallbacks.add(cb)
                        } catch (_: Exception) {
                        }
                    }
                }

                override fun onCancel(arguments: Any?) {
                    unregisterWifiCallback()
                }
            })

        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, CHANNEL)
            .setMethodCallHandler { call, result ->
                when (call.method) {
                    "getAppEnvironment" -> {
                        val dataDir = File(filesDir, "orcsync").apply { mkdirs() }.absolutePath
                        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim()
                            .ifEmpty { "Android Device" }
                        val saf = getOrStartSafBridge(applicationContext)
                        result.success(
                            mapOf(
                                "data_dir" to dataDir,
                                "device_name" to deviceName,
                                "saf_bridge_addr" to saf.address,
                                "saf_bridge_token" to saf.token,
                            )
                        )
                    }

                    "pickSafFolder" -> {
                        val writable = call.argument<Boolean>("writable") ?: false
                        val preferDownloadOrSync =
                            call.argument<Boolean>("prefer_download_orcsync") ?: false
                        pendingSafResult = result
                        pendingSafWritable = writable
                        val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or
                            Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION or
                            Intent.FLAG_GRANT_PREFIX_URI_PERMISSION or
                            if (writable) Intent.FLAG_GRANT_WRITE_URI_PERMISSION else 0
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
                            addFlags(flags)
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                                (writable || preferDownloadOrSync)
                            ) {
                                var initialDocId = "primary:Download"
                                try {
                                    val dlDir = Environment.getExternalStoragePublicDirectory(
                                        Environment.DIRECTORY_DOWNLOADS
                                    )
                                    val orcDir = File(dlDir, "ORCSync")
                                    if (!orcDir.exists()) {
                                        orcDir.mkdirs()
                                    }
                                    if (orcDir.exists() && orcDir.isDirectory) {
                                        initialDocId = "primary:Download/ORCSync"
                                    }
                                } catch (_: Exception) {
                                }
                                try {
                                    val initialUri = DocumentsContract.buildDocumentUri(
                                        "com.android.externalstorage.documents",
                                        initialDocId
                                    )
                                    putExtra(DocumentsContract.EXTRA_INITIAL_URI, initialUri)
                                } catch (_: Exception) {
                                }
                            }
                        }
                        startActivityForResult(intent, REQ_PICK_SAF_FOLDER)
                    }

                    "exportTextFile" -> {
                        val filename = call.argument<String>("filename") ?: "orcsync-logs.log"
                        val content = call.argument<String>("content") ?: ""
                        pendingExportResult = result
                        pendingExportContent = content
                        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "text/plain"
                            putExtra(Intent.EXTRA_TITLE, filename)
                        }
                        startActivityForResult(intent, REQ_CREATE_LOG_DOC)
                    }

                    "exportBackupFile" -> {
                        val filename = call.argument<String>("filename") ?: "orcsync-backup.orcsync"
                        val content = call.argument<String>("content") ?: ""
                        pendingBackupExportResult = result
                        pendingBackupExportContent = content
                        val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "application/json"
                            putExtra(Intent.EXTRA_TITLE, filename)
                        }
                        startActivityForResult(intent, REQ_EXPORT_BACKUP_DOC)
                    }

                    "pickBackupFile" -> {
                        pendingBackupImportResult = result
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "*/*"
                        }
                        startActivityForResult(intent, REQ_IMPORT_BACKUP_DOC)
                    }

                    "pickSafFiles" -> {
                        pendingSafFilesResult = result
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                            addCategory(Intent.CATEGORY_OPENABLE)
                            type = "*/*"
                            putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                            addFlags(
                                Intent.FLAG_GRANT_READ_URI_PERMISSION or
                                    Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
                            )
                        }
                        startActivityForResult(intent, REQ_PICK_SAF_FILES)
                    }

                    "shareFile" -> {
                        val path = call.argument<String>("path")
                        val mime = call.argument<String>("mime_type") ?: "*/*"
                        if (path.isNullOrEmpty()) {
                            result.success(null)
                            return@setMethodCallHandler
                        }
                        val shareIntent = Intent(Intent.ACTION_SEND).apply {
                            type = mime
                            putExtra(Intent.EXTRA_TEXT, "Exported file: $path")
                        }
                        startActivity(Intent.createChooser(shareIntent, "Share exported file"))
                        result.success(null)
                    }

                    "scanQrCode" -> {
                        val options = GmsBarcodeScannerOptions.Builder()
                            .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
                            .enableAutoZoom()
                            .build()
                        val scanner = GmsBarcodeScanning.getClient(this, options)
                        scanner.startScan()
                            .addOnSuccessListener { barcode ->
                                result.success(barcode.rawValue)
                            }
                            .addOnCanceledListener {
                                result.success(null)
                            }
                            .addOnFailureListener { e ->
                                result.error(
                                    "QR_SCAN_FAILED",
                                    e.message ?: "QR scanner is unavailable on this device",
                                    null
                                )
                            }
                    }

                    "setBackgroundSyncService" -> {
                        val active = call.argument<Boolean>("active") ?: false
                        val highPower = call.argument<Boolean>("high_power") ?: false
                        val statusText = call.argument<String>("status_text")
                            ?: "Background sync active on Wi-Fi"
                        if (active) {
                            OrcsyncSyncService.startOrUpdate(applicationContext, statusText, highPower)
                        } else {
                            OrcsyncSyncService.stop(applicationContext)
                        }
                        result.success(null)
                    }

                    "setMulticastLock" -> {
                        val enabled = call.argument<Boolean>("enabled") ?: false
                        setMulticastLock(enabled)
                        result.success(null)
                    }

                    "setWatchedSafUris" -> {
                        val uris = (call.argument<List<*>>("uris") ?: emptyList<Any>())
                            .mapNotNull { it?.toString() }
                        sourceObs.setWatchedUris(uris)
                        result.success(null)
                    }

                    "isIgnoringBatteryOptimizations" -> {
                        val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
                        val ignoring = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && pm != null) {
                            pm.isIgnoringBatteryOptimizations(packageName)
                        } else {
                            true
                        }
                        result.success(ignoring)
                    }

                    "requestBackgroundPermissions" -> {
                        requestAndroidBackgroundPermissions()
                        result.success(null)
                    }

                    "openFolder" -> {
                        val path = call.argument<String>("path") ?: ""
                        result.success(openFolderExternallyDetailed(path).first)
                    }

                    "openFolderDetailed" -> {
                        val path = call.argument<String>("path") ?: ""
                        val (opened, reason) = openFolderExternallyDetailed(path)
                        result.success(mapOf("opened" to opened, "reason" to reason))
                    }

                    "openExternalUrl" -> {
                        val rawUrl = call.argument<String>("url")?.trim() ?: ""
                        result.success(openExternalHttpsUrl(rawUrl))
                    }

                    else -> result.notImplemented()
                }
            }
    }

    private fun isAppPrivatePath(rawPath: String): Boolean {
        val cleaned = if (rawPath.startsWith("file://", ignoreCase = true)) {
            Uri.parse(rawPath).path ?: rawPath
        } else {
            rawPath
        }.replace('\\', '/').trimEnd('/')
        val appFilesRoot = try {
            filesDir.absolutePath.replace('\\', '/').trimEnd('/')
        } catch (_: Exception) {
            ""
        }
        return cleaned.startsWith("/data/user/") ||
            cleaned.startsWith("/data/data/") ||
            (appFilesRoot.isNotEmpty() && (cleaned == appFilesRoot || cleaned.startsWith("$appFilesRoot/")))
    }

    private fun openFolderExternallyDetailed(pathOrUri: String): Pair<Boolean, String> {
        val trimmed = pathOrUri.trim()
        if (trimmed.isEmpty()) return Pair(false, "no_handler")
        return try {
            if (trimmed.startsWith("content://", ignoreCase = true)) {
                openSafFolderUriDetailed(Uri.parse(trimmed))
            } else if (isAppPrivatePath(trimmed)) {
                // Never fall back to opening Internal Storage root for app-private storage (ADR-0003 D4).
                Pair(false, "app_private_inaccessible")
            } else {
                openLocalFolderPathDetailed(trimmed)
            }
        } catch (_: SecurityException) {
            Pair(false, "permission_denied")
        } catch (_: Exception) {
            Pair(false, "no_handler")
        }
    }

    private fun isDocumentsUiScreenshotsShortcutTrap(authority: String, docId: String?): Boolean {
        return authority.equals("com.android.externalstorage.documents", ignoreCase = true) &&
            docId.equals("primary:Pictures/Screenshots", ignoreCase = true)
    }

    private fun openSafFolderUriDetailed(uri: Uri): Pair<Boolean, String> {
        val authority = uri.authority ?: "com.android.externalstorage.documents"
        // Prefer getDocumentId first so `/tree/<root>/document/<subfolder>` URIs open the
        // exact subfolder rather than its parent tree root.
        val docId = try {
            DocumentsContract.getDocumentId(uri)
        } catch (_: Exception) {
            try {
                DocumentsContract.getTreeDocumentId(uri)
            } catch (_: Exception) {
                null
            }
        }

        val treeDocUri = if (docId != null) {
            try {
                DocumentsContract.buildDocumentUriUsingTree(uri, docId)
            } catch (_: Exception) {
                null
            }
        } else {
            null
        }
        val standaloneDocUri = if (docId != null) {
            try {
                DocumentsContract.buildDocumentUri(authority, docId)
            } catch (_: Exception) {
                null
            }
        } else {
            null
        }

        val candidates = mutableListOf<Intent>()
        // DocumentsUIGoogle intercepts the exact standalone URI
        // `.../document/primary%3APictures%2FScreenshots` via `launchToScreenshots` ->
        // `loadShortcut()` which returns null and falls back to Downloads. Using a `/tree/.../document/...`
        // URI bypasses `launchToScreenshots` and goes straight to `LoadDocStackTask`.
        val bypassScreenshotsTrap = isDocumentsUiScreenshotsShortcutTrap(authority, docId)
        val screenshotsSafeTreeUri = if (bypassScreenshotsTrap && docId != null) {
            treeDocUri ?: try {
                DocumentsContract.buildDocumentUriUsingTree(
                    DocumentsContract.buildTreeDocumentUri(authority, docId),
                    docId
                )
            } catch (_: Exception) {
                null
            }
        } else {
            null
        }
        val primaryDocumentsUiUri = screenshotsSafeTreeUri ?: standaloneDocUri
        // 1. Prefer AOSP / Google DocumentsUI directly because it reliably honors subfolder
        //    `vnd.android.document/directory` URIs instead of dropping the user at storage root.
        if (primaryDocumentsUiUri != null) {
            for (pkg in listOf("com.google.android.documentsui", "com.android.documentsui")) {
                candidates.add(
                    Intent(Intent.ACTION_VIEW).apply {
                        setPackage(pkg)
                        setDataAndType(primaryDocumentsUiUri, DocumentsContract.Document.MIME_TYPE_DIR)
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                            putExtra(
                                DocumentsContract.EXTRA_INITIAL_URI,
                                treeDocUri ?: primaryDocumentsUiUri
                            )
                        }
                        addFlags(
                            (if (screenshotsSafeTreeUri != null) Intent.FLAG_GRANT_READ_URI_PERMISSION else 0) or
                                Intent.FLAG_ACTIVITY_NEW_TASK
                        )
                    }
                )
            }
        }
        if (treeDocUri != null) {
            candidates.add(
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(treeDocUri, DocumentsContract.Document.MIME_TYPE_DIR)
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                        putExtra(DocumentsContract.EXTRA_INITIAL_URI, treeDocUri)
                    }
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            )
        }
        if (standaloneDocUri != null) {
            candidates.add(
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(standaloneDocUri, DocumentsContract.Document.MIME_TYPE_DIR)
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                        putExtra(DocumentsContract.EXTRA_INITIAL_URI, standaloneDocUri)
                    }
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            )
        }
        candidates.add(
            Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, DocumentsContract.Document.MIME_TYPE_DIR)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
        )
        if (treeDocUri != null) {
            candidates.add(
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(treeDocUri, "resource/folder")
                    addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            )
        }
        if (standaloneDocUri != null) {
            candidates.add(
                Intent(Intent.ACTION_VIEW).apply {
                    setDataAndType(standaloneDocUri, "resource/folder")
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
            )
        }

        return if (tryStartFirstFolderIntent(candidates)) {
            Pair(true, "opened")
        } else {
            Pair(false, "no_handler")
        }
    }

    private fun openLocalFolderPathDetailed(localPath: String): Pair<Boolean, String> {
        val rawPath = if (localPath.startsWith("file://", ignoreCase = true)) {
            Uri.parse(localPath).path ?: localPath
        } else {
            localPath
        }
        val normalized = rawPath.replace('\\', '/').trimEnd('/')
        val candidates = mutableListOf<Intent>()

        val externalRoots = buildList {
            try {
                add(Environment.getExternalStorageDirectory().absolutePath.trimEnd('/'))
            } catch (_: Exception) {
            }
            add("/storage/emulated/0")
            add("/sdcard")
        }.distinct()

        var matchedExternal = false
        for (extRoot in externalRoots) {
            if (normalized == extRoot || normalized.startsWith("$extRoot/")) {
                val rel = normalized.removePrefix(extRoot).trimStart('/')
                val docId = "primary:$rel"
                val docUri = DocumentsContract.buildDocumentUri(
                    "com.android.externalstorage.documents",
                    docId
                )
                val preferredDocUri = if (
                    isDocumentsUiScreenshotsShortcutTrap("com.android.externalstorage.documents", docId)
                ) {
                    try {
                        DocumentsContract.buildDocumentUriUsingTree(
                            DocumentsContract.buildTreeDocumentUri(
                                "com.android.externalstorage.documents",
                                docId
                            ),
                            docId
                        )
                    } catch (_: Exception) {
                        docUri
                    }
                } else {
                    docUri
                }
                for (pkg in listOf("com.google.android.documentsui", "com.android.documentsui")) {
                    candidates.add(
                        Intent(Intent.ACTION_VIEW).apply {
                            setPackage(pkg)
                            setDataAndType(preferredDocUri, DocumentsContract.Document.MIME_TYPE_DIR)
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                                putExtra(DocumentsContract.EXTRA_INITIAL_URI, preferredDocUri)
                            }
                            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        }
                    )
                }
                candidates.add(
                    Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(docUri, DocumentsContract.Document.MIME_TYPE_DIR)
                        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    }
                )
                candidates.add(
                    Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(docUri, "resource/folder")
                        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    }
                )
                matchedExternal = true
                break
            }
        }

        // Also support removable SD card paths such as `/storage/XXXX-XXXX/Folder`
        if (!matchedExternal && normalized.startsWith("/storage/")) {
            val rest = normalized.removePrefix("/storage/")
            val volumeId = rest.substringBefore('/')
            if (volumeId.isNotEmpty() && volumeId != "emulated" && volumeId != "self") {
                val rel = if (rest.contains('/')) rest.substringAfter('/').trimStart('/') else ""
                val docUri = DocumentsContract.buildDocumentUri(
                    "com.android.externalstorage.documents",
                    "$volumeId:$rel"
                )
                for (pkg in listOf("com.google.android.documentsui", "com.android.documentsui")) {
                    candidates.add(
                        Intent(Intent.ACTION_VIEW).apply {
                            setPackage(pkg)
                            setDataAndType(docUri, DocumentsContract.Document.MIME_TYPE_DIR)
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                                putExtra(DocumentsContract.EXTRA_INITIAL_URI, docUri)
                            }
                            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        }
                    )
                }
                candidates.add(
                    Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(docUri, DocumentsContract.Document.MIME_TYPE_DIR)
                        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    }
                )
                candidates.add(
                    Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(docUri, "resource/folder")
                        addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    }
                )
            }
        }

        return if (candidates.isNotEmpty() && tryStartFirstFolderIntent(candidates)) {
            Pair(true, "opened")
        } else {
            Pair(false, "no_handler")
        }
    }

    private fun tryStartFirstFolderIntent(candidates: List<Intent>): Boolean {
        for (intent in candidates) {
            try {
                startActivity(intent)
                return true
            } catch (_: ActivityNotFoundException) {
                // Try next handler / MIME fallback
            } catch (_: SecurityException) {
                // Provider rejected grant or URI variant; try next variant
            } catch (_: Exception) {
                // Try next candidate
            }
        }
        return false
    }

    private fun isCurrentlyOnLan(cm: ConnectivityManager): Boolean {
        return try {
            val active = cm.activeNetwork ?: return false
            val caps = cm.getNetworkCapabilities(active) ?: return false
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) ||
                caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
        } catch (_: Exception) {
            false
        }
    }

    private fun unregisterWifiCallback() {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
        val cbs = lanCallbacks.toList()
        lanCallbacks.clear()
        activeLanNetworks.clear()
        for (cb in cbs) {
            try {
                cm?.unregisterNetworkCallback(cb)
            } catch (_: Exception) {
            }
        }
    }

    private fun setMulticastLock(enabled: Boolean) {
        try {
            if (enabled) {
                if (multicastLock == null) {
                    val wm = applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
                    multicastLock = wm?.createMulticastLock("Orcsync::LanDiscovery")?.apply {
                        setReferenceCounted(false)
                    }
                }
                if (multicastLock?.isHeld == false) {
                    multicastLock?.acquire()
                }
            } else {
                if (multicastLock?.isHeld == true) {
                    multicastLock?.release()
                }
            }
        } catch (_: Exception) {
        }
    }

    private fun openExternalHttpsUrl(rawUrl: String): Boolean {
        if (rawUrl.isEmpty()) return false
        val uri = try {
            Uri.parse(rawUrl)
        } catch (_: Exception) {
            return false
        }
        if (!uri.scheme.equals("https", ignoreCase = true) || uri.host.isNullOrBlank()) {
            return false
        }
        return try {
            val intent = Intent(Intent.ACTION_VIEW, uri).apply {
                addCategory(Intent.CATEGORY_BROWSABLE)
            }
            startActivity(intent)
            true
        } catch (_: Exception) {
            false
        }
    }

    private fun requestAndroidBackgroundPermissions() {
        // 1. Request notification permission on Android 13+ so background sync service can run visibly
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                try {
                    requestPermissions(
                        arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                        REQ_POST_NOTIFICATIONS
                    )
                } catch (_: Exception) {
                }
            }
        }
        // 2. Open standard system battery settings (Play Store compliant: does not declare
        //    restricted REQUEST_IGNORE_BATTERY_OPTIMIZATIONS permission).
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager
            if (pm != null && !pm.isIgnoringBatteryOptimizations(packageName)) {
                try {
                    startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
                } catch (_: Exception) {
                    try {
                        val appDetails = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
                            data = Uri.parse("package:$packageName")
                        }
                        startActivity(appDetails)
                    } catch (_: Exception) {
                    }
                }
            }
        }
    }

    override fun onPause() {
        setMulticastLock(false)
        super.onPause()
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        if (wifiDirectManager?.onRequestPermissionsResult(requestCode, grantResults) == true) {
            return
        }
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
    }

    override fun onDestroy() {
        sourceChangeObserver?.dispose()
        sourceChangeObserver = null
        wifiDirectManager?.dispose()
        wifiDirectManager = null
        unregisterWifiCallback()
        setMulticastLock(false)
        super.onDestroy()
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)

        if (requestCode == REQ_PICK_SAF_FOLDER) {
            val cb = pendingSafResult
            val wantWritable = pendingSafWritable
            pendingSafResult = null
            pendingSafWritable = false
            if (resultCode == Activity.RESULT_OK && data?.data != null) {
                val uri: Uri = data.data!!
                val grantFlags = if (wantWritable) {
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                } else {
                    Intent.FLAG_GRANT_READ_URI_PERMISSION
                }
                try {
                    contentResolver.takePersistableUriPermission(uri, grantFlags)
                } catch (_: SecurityException) {
                    if (wantWritable) {
                        cb?.error(
                            "SAF_WRITE_PERMISSION_DENIED",
                            "Selected folder does not grant write permission. Please pick a subfolder under Documents, Pictures, Download, or SD card.",
                            null
                        )
                        return
                    }
                }
                if (wantWritable) {
                    val hasWrite = contentResolver.persistedUriPermissions.any {
                        it.uri == uri && it.isReadPermission && it.isWritePermission
                    }
                    if (!hasWrite) {
                        cb?.error(
                            "SAF_WRITE_PERMISSION_DENIED",
                            "Selected folder does not grant write permission. Please pick a subfolder under Documents, Pictures, Download, or SD card.",
                            null
                        )
                        return
                    }
                }
                val docId = DocumentsContract.getTreeDocumentId(uri)
                val label = docId.substringAfterLast(':').substringAfterLast('/').ifEmpty { "Folder" }
                cb?.success(mapOf("uri" to uri.toString(), "label" to label, "writable" to wantWritable))
            } else {
                cb?.success(null)
            }
            return
        }

        if (requestCode == REQ_CREATE_LOG_DOC) {
            val cb = pendingExportResult
            val content = pendingExportContent ?: ""
            pendingExportResult = null
            pendingExportContent = null
            if (resultCode == Activity.RESULT_OK && data?.data != null) {
                val uri: Uri = data.data!!
                try {
                    contentResolver.openOutputStream(uri)?.use { out ->
                        out.write(content.toByteArray(Charsets.UTF_8))
                        out.flush()
                    }
                    cb?.success(uri.toString())
                } catch (e: Exception) {
                    cb?.error("EXPORT_FAILED", e.message, null)
                }
            } else {
                cb?.success(null)
            }
            return
        }

        if (requestCode == REQ_EXPORT_BACKUP_DOC) {
            val cb = pendingBackupExportResult
            val content = pendingBackupExportContent ?: ""
            pendingBackupExportResult = null
            pendingBackupExportContent = null
            if (resultCode == Activity.RESULT_OK && data?.data != null) {
                val uri: Uri = data.data!!
                try {
                    contentResolver.openOutputStream(uri)?.use { out ->
                        out.write(content.toByteArray(Charsets.UTF_8))
                        out.flush()
                    }
                    cb?.success(uri.toString())
                } catch (e: Exception) {
                    cb?.error("BACKUP_EXPORT_FAILED", e.message, null)
                }
            } else {
                cb?.success(null)
            }
            return
        }

        if (requestCode == REQ_IMPORT_BACKUP_DOC) {
            val cb = pendingBackupImportResult
            pendingBackupImportResult = null
            if (resultCode == Activity.RESULT_OK && data?.data != null) {
                val uri: Uri = data.data!!
                try {
                    val maxBytes = 60 * 1024 * 1024
                    val bytes = contentResolver.openInputStream(uri)?.use { input ->
                        val out = java.io.ByteArrayOutputStream()
                        val buf = ByteArray(16384)
                        var total = 0
                        while (true) {
                            val read = input.read(buf)
                            if (read <= 0) break
                            total += read
                            if (total > maxBytes) {
                                throw IllegalStateException("Backup file exceeds maximum supported size (60 MiB)")
                            }
                            out.write(buf, 0, read)
                        }
                        out.toByteArray()
                    }
                    if (bytes == null) {
                        cb?.error("BACKUP_IMPORT_FAILED", "Could not read selected backup file", null)
                    } else {
                        cb?.success(String(bytes, Charsets.UTF_8))
                    }
                } catch (e: Exception) {
                    cb?.error("BACKUP_IMPORT_FAILED", e.message, null)
                }
            } else {
                cb?.success(null)
            }
            return
        }

        if (requestCode == REQ_PICK_SAF_FILES) {
            val cb = pendingSafFilesResult
            pendingSafFilesResult = null
            if (resultCode != Activity.RESULT_OK || data == null) {
                cb?.success(null)
                return
            }
            val uris = mutableListOf<Uri>()
            val clip = data.clipData
            if (clip != null && clip.itemCount > 0) {
                for (i in 0 until clip.itemCount) {
                    clip.getItemAt(i)?.uri?.let { uris.add(it) }
                }
            } else {
                data.data?.let { uris.add(it) }
            }
            if (uris.isEmpty()) {
                cb?.success(null)
                return
            }
            val picked = uris.map { uri ->
                try {
                    contentResolver.takePersistableUriPermission(
                        uri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION
                    )
                } catch (_: SecurityException) {
                    // Some providers grant temporary read access only; still readable during session.
                }
                var displayName = uri.lastPathSegment?.substringAfterLast('/')?.ifEmpty { "file" } ?: "file"
                var sizeBytes: Long? = null
                try {
                    contentResolver.query(
                        uri,
                        arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE),
                        null,
                        null,
                        null
                    )?.use { cursor ->
                        if (cursor.moveToFirst()) {
                            val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                            if (nameIdx >= 0 && !cursor.isNull(nameIdx)) {
                                val queried = cursor.getString(nameIdx)?.trim()
                                if (!queried.isNullOrEmpty()) displayName = queried
                            }
                            val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                            if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                                val sz = cursor.getLong(sizeIdx)
                                if (sz >= 0) sizeBytes = sz
                            }
                        }
                    }
                } catch (_: Exception) {
                }
                val entry = mutableMapOf<String, Any>(
                    "uri" to uri.toString(),
                    "name" to displayName,
                )
                if (sizeBytes != null) {
                    entry["size_bytes"] = sizeBytes!!
                }
                entry
            }
            cb?.success(picked)
        }
    }
}
