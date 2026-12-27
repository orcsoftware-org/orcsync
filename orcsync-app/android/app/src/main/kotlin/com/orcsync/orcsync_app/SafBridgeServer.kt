package com.orcsync.orcsync_app

import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.StatFs
import android.provider.DocumentsContract
import org.json.JSONArray
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketTimeoutException
import java.net.URLDecoder
import java.security.MessageDigest
import java.util.ArrayDeque
import java.util.UUID
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutorService
import java.util.concurrent.RejectedExecutionException
import java.util.concurrent.ThreadPoolExecutor
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Loopback-only authenticated HTTP bridge exposing Android Storage Access Framework (SAF)
 * `content://` tree URIs to embedded `liborcsync_core.so` without requiring broad filesystem permissions.
 *
 * Supports read-only source endpoints (`/check`, `/list`, `/stat`, `/read`) and
 * read/write receiver target endpoints (`/target/...`) per ADR-0003.
 */
class SafBridgeServer(private val appContext: Context) {
    companion object {
        private const val INITIAL_HEADER_TIMEOUT_MS = 5_000
        private const val IDLE_KEEP_ALIVE_TIMEOUT_MS = 30_000
    }

    private class HttpResponse(
        val stream: OutputStream,
        var keepAlive: Boolean,
    )

    val token: String = UUID.randomUUID().toString().replace("-", "")
    private val serverSocket: ServerSocket =
        ServerSocket(0, 32, InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1)))
    val port: Int get() = serverSocket.localPort
    val address: String get() = "127.0.0.1:$port"

    private val running = AtomicBoolean(true)
    private val pool: ExecutorService = ThreadPoolExecutor(
        2,
        16,
        30L,
        TimeUnit.SECONDS,
        ArrayBlockingQueue(32),
        ThreadPoolExecutor.AbortPolicy()
    )
    private val dirIdCache = ConcurrentHashMap<String, String>()
    private val dirCreateLock = Any()
    private val acceptThread: Thread = Thread({ acceptLoop() }, "orcsync-saf-bridge").apply {
        isDaemon = true
        start()
    }

    fun close() {
        if (running.compareAndSet(true, false)) {
            try {
                serverSocket.close()
            } catch (_: Exception) {
            }
            pool.shutdownNow()
        }
    }

    private fun acceptLoop() {
        while (running.get()) {
            val socket = try {
                serverSocket.accept()
            } catch (_: Exception) {
                if (!running.get()) break else continue
            }
            try {
                pool.execute { handleClient(socket) }
            } catch (_: RejectedExecutionException) {
                try {
                    socket.close()
                } catch (_: Exception) {
                }
            }
        }
    }

    private fun handleClient(socket: Socket) {
        socket.use { sock ->
            try {
                try {
                    sock.tcpNoDelay = true
                    // Short initial header deadline prevents unauthenticated slowloris sockets (ADR-0010 D8).
                    sock.soTimeout = INITIAL_HEADER_TIMEOUT_MS
                } catch (_: Exception) {
                }
                val input = BufferedInputStream(sock.getInputStream())
                val rawOutput = sock.getOutputStream()

                while (running.get()) {
                    val headerText = try {
                        readHttpHeaders(input)
                    } catch (_: SocketTimeoutException) {
                        null
                    } ?: break

                    val lines = headerText.split("\r\n")
                    val requestLine = lines.firstOrNull() ?: break
                    val parts = requestLine.split(" ")
                    val response = HttpResponse(rawOutput, keepAlive = false)
                    if (parts.size < 2) {
                        writeTextResponse(response, 400, "Bad Request", "malformed request line")
                        break
                    }
                    val method = parts[0].uppercase()
                    if (method != "GET" && method != "POST" && method != "DELETE") {
                        writeTextResponse(response, 405, "Method Not Allowed", "method not allowed")
                        break
                    }

                    var providedToken: String? = null
                    var contentLength = 0L
                    var connectionHeader: String? = null
                    for (i in 1 until lines.size) {
                        val line = lines[i]
                        val colon = line.indexOf(':')
                        if (colon > 0) {
                            val key = line.substring(0, colon).trim()
                            val value = line.substring(colon + 1).trim()
                            if (key.equals("X-Orcsync-Saf-Token", ignoreCase = true)) {
                                providedToken = value
                            } else if (key.equals("Content-Length", ignoreCase = true)) {
                                contentLength = value.toLongOrNull() ?: -1L
                            } else if (key.equals("Connection", ignoreCase = true)) {
                                connectionHeader = value
                            }
                        }
                    }
                    val tokenBytes = token.toByteArray(Charsets.UTF_8)
                    val providedBytes = providedToken?.toByteArray(Charsets.UTF_8)
                    if (providedBytes == null || !MessageDigest.isEqual(providedBytes, tokenBytes)) {
                        writeTextResponse(response, 403, "Forbidden", "unauthorized")
                        break
                    }
                    try {
                        sock.soTimeout = IDLE_KEEP_ALIVE_TIMEOUT_MS
                    } catch (_: Exception) {
                    }

                    val clientWantsKeepAlive = connectionHeader
                        ?.split(',')
                        ?.none { it.trim().equals("close", ignoreCase = true) }
                        ?: true

                    val fullTarget = parts[1]
                    val qIdx = fullTarget.indexOf('?')
                    val path = if (qIdx >= 0) fullTarget.substring(0, qIdx) else fullTarget
                    val query = if (qIdx >= 0) parseQuery(fullTarget.substring(qIdx + 1)) else emptyMap()

                    // Fixed-length endpoints without a request body can safely stay open for keep-alive.
                    // `/read` & `/target/read` stream to EOF (`keepAlive = false`), and `/target/write`
                    // enables `keepAlive` only after consuming all `contentLength` request bytes.
                    val isStreamingRead = method == "GET" && (path == "/read" || path == "/target/read")
                    val isTargetWrite = method == "POST" && path == "/target/write"
                    if (!isStreamingRead && !isTargetWrite && contentLength == 0L) {
                        response.keepAlive = clientWantsKeepAlive
                    }

                    when {
                        method == "GET" && path == "/check" -> handleCheck(query["tree_uri"], response)
                        method == "GET" && path == "/list" -> handleList(query["tree_uri"], response)
                        method == "GET" && path == "/stat" -> handleStat(query["doc_uri"], query["rel_path"], response)
                        method == "GET" && path == "/read" -> handleRead(
                            query["doc_uri"],
                            query["offset"]?.toLongOrNull() ?: 0L,
                            response
                        )
                        // ADR-0003 receiver target endpoints
                        method == "GET" && path == "/target/check" -> handleTargetCheck(query["root_uri"], response)
                        method == "POST" && path == "/target/resolve_subfolder" -> handleTargetResolveSubfolder(
                            query["root_uri"],
                            query["name"],
                            response
                        )
                        method == "GET" && path == "/target/stat" -> handleTargetStat(
                            query["root_uri"],
                            query["rel_path"],
                            response
                        )
                        method == "GET" && path == "/target/read" -> handleTargetRead(
                            query["root_uri"],
                            query["rel_path"],
                            query["offset"]?.toLongOrNull() ?: 0L,
                            response
                        )
                        method == "POST" && path == "/target/write" -> handleTargetWrite(
                            query["root_uri"],
                            query["rel_path"],
                            query["mime"] ?: "application/octet-stream",
                            query["atomic"] != "false",
                            query["fsync"] != "false",
                            query["replace"] == "true" || query["replace"] == "1",
                            contentLength,
                            clientWantsKeepAlive,
                            input,
                            response
                        )
                        method == "POST" && path == "/target/move" -> handleTargetMove(
                            query["root_uri"],
                            query["src_rel"],
                            query["dst_rel"],
                            response
                        )
                        method == "DELETE" && path == "/target/file" -> handleTargetDeleteFile(
                            query["root_uri"],
                            query["rel_path"],
                            response
                        )
                        method == "DELETE" && path == "/target/empty_dir" -> handleTargetDeleteEmptyDir(
                            query["root_uri"],
                            query["rel_path"],
                            response
                        )
                        else -> writeTextResponse(response, 404, "Not Found", "unknown endpoint")
                    }

                    if (!response.keepAlive) {
                        break
                    }
                }
            } catch (e: Exception) {
                try {
                    writeTextResponse(
                        HttpResponse(sock.getOutputStream(), keepAlive = false),
                        500,
                        "Internal Server Error",
                        e.message ?: "internal error"
                    )
                } catch (_: Exception) {
                }
            }
        }
    }

    private fun handleCheck(treeUriStr: String?, output: HttpResponse) {
        if (treeUriStr.isNullOrBlank()) {
            writeJsonResponse(
                output,
                200,
                JSONObject().put("state", "unavailable").put("detail", "empty tree_uri")
            )
            return
        }
        val uri = Uri.parse(treeUriStr)
        val resolver = appContext.contentResolver
        val hasPersisted = resolver.persistedUriPermissions.any {
            it.uri == uri && it.isReadPermission
        }
        var detail = ""
        val state = try {
            val rootDocId = DocumentsContract.getTreeDocumentId(uri)
            val rootDocUri = DocumentsContract.buildDocumentUriUsingTree(uri, rootDocId)
            val rootOk = resolver.query(
                rootDocUri,
                arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID),
                null,
                null,
                null
            )?.use { cursor -> cursor.moveToFirst() } ?: false

            if (rootOk) {
                "available"
            } else {
                // Fallback: verify child listing works on providers that return empty root row
                val childrenUri =
                    DocumentsContract.buildChildDocumentsUriUsingTree(uri, rootDocId)
                val childrenCursor = resolver.query(
                    childrenUri,
                    arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID),
                    null,
                    null,
                    null
                )
                if (childrenCursor != null) {
                    childrenCursor.close()
                    "available"
                } else if (hasPersisted) {
                    "available"
                } else {
                    detail = "SAF query returned null/empty for $rootDocId (persisted=$hasPersisted)"
                    "unavailable"
                }
            }
        } catch (se: SecurityException) {
            detail = se.message ?: "SecurityException querying SAF tree"
            "permission_denied"
        } catch (e: Exception) {
            detail = "${e.javaClass.simpleName}: ${e.message}"
            if (hasPersisted) "available" else "unavailable"
        }
        val resp = JSONObject().put("state", state)
        if (detail.isNotEmpty()) {
            resp.put("detail", detail)
        }
        writeJsonResponse(output, 200, resp)
    }

    private fun handleList(treeUriStr: String?, output: HttpResponse) {
        if (treeUriStr.isNullOrBlank()) {
            writeTextResponse(output, 400, "Bad Request", "missing tree_uri")
            return
        }
        val treeUri = Uri.parse(treeUriStr)
        val resolver = appContext.contentResolver
        val entries = JSONArray()
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED
        )

        var outcome = "complete"
        var diagnosticMessage: String? = null

        try {
            val rootDocId = DocumentsContract.getTreeDocumentId(treeUri)
            val stack = ArrayDeque<Pair<String, String>>()
            stack.push(Pair(rootDocId, ""))

            while (stack.isNotEmpty()) {
                val (parentDocId, relPrefix) = stack.pop()
                val childrenUri =
                    DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)

                val cursor = resolver.query(childrenUri, projection, null, null, null)
                if (cursor == null) {
                    outcome = "partial"
                    diagnosticMessage = "Null cursor returned for SAF directory"
                    continue
                }
                cursor.use { c ->
                    val colId = c.getColumnIndex(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
                    val colName = c.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
                    val colMime = c.getColumnIndex(DocumentsContract.Document.COLUMN_MIME_TYPE)
                    val colSize = c.getColumnIndex(DocumentsContract.Document.COLUMN_SIZE)
                    val colMod = c.getColumnIndex(DocumentsContract.Document.COLUMN_LAST_MODIFIED)

                    while (c.moveToNext()) {
                        val docId = if (colId >= 0) c.getString(colId) else null
                        if (docId.isNullOrEmpty()) continue
                        val name = (if (colName >= 0) c.getString(colName) else null) ?: continue
                        if (name == ".orcsync_internal" || name == "." || name == "..") continue
                        val safeName = name.replace('/', '_').replace('\\', '_')
                        val relPath = if (relPrefix.isEmpty()) safeName else "$relPrefix/$safeName"
                        val mime = if (colMime >= 0) c.getString(colMime) else ""

                        if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
                            stack.push(Pair(docId, relPath))
                        } else {
                            val size = if (colSize >= 0 && !c.isNull(colSize)) c.getLong(colSize) else 0L
                            val modMs = if (colMod >= 0 && !c.isNull(colMod)) c.getLong(colMod) else 0L
                            val docUri = DocumentsContract.buildDocumentUriUsingTree(treeUri, docId)

                            val obj = JSONObject()
                                .put("document_uri", docUri.toString())
                                .put("relative_path", relPath)
                                .put("filename", safeName)
                                .put("size_bytes", size.coerceAtLeast(0L))
                            if (modMs > 0L) {
                                obj.put("modified_ms", modMs)
                            }
                            entries.put(obj)
                        }
                    }
                }
            }
        } catch (se: SecurityException) {
            outcome = "permission_denied"
            diagnosticMessage = se.message ?: "SAF permission denied"
        } catch (e: Exception) {
            outcome = if (entries.length() > 0) "partial" else "unavailable"
            diagnosticMessage = e.message ?: "SAF enumeration error"
        }

        val resp = JSONObject()
            .put("outcome", outcome)
            .put("entries", entries)
        if (diagnosticMessage != null) {
            resp.put("diagnostic_message", diagnosticMessage)
        }
        writeJsonResponse(output, 200, resp)
    }

    private fun handleStat(docUriStr: String?, relPathHint: String?, output: HttpResponse) {
        if (docUriStr.isNullOrBlank()) {
            writeTextResponse(output, 400, "Bad Request", "missing doc_uri")
            return
        }
        val docUri = Uri.parse(docUriStr)
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED
        )
        try {
            val cursor = appContext.contentResolver.query(docUri, projection, null, null, null)
            if (cursor == null) {
                writeTextResponse(output, 404, "Not Found", "document not found")
                return
            }
            cursor.use { c ->
                if (!c.moveToFirst()) {
                    writeTextResponse(output, 404, "Not Found", "document not found")
                    return
                }
                val colName = c.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
                val colSize = c.getColumnIndex(DocumentsContract.Document.COLUMN_SIZE)
                val colMod = c.getColumnIndex(DocumentsContract.Document.COLUMN_LAST_MODIFIED)

                val rawName = (if (colName >= 0) c.getString(colName) else null) ?: "file"
                val safeName = rawName.replace('/', '_').replace('\\', '_')
                val relPath = if (!relPathHint.isNullOrBlank()) relPathHint else safeName
                val size = if (colSize >= 0 && !c.isNull(colSize)) c.getLong(colSize) else 0L
                val modMs = if (colMod >= 0 && !c.isNull(colMod)) c.getLong(colMod) else 0L

                val obj = JSONObject()
                    .put("document_uri", docUriStr)
                    .put("relative_path", relPath)
                    .put("filename", safeName)
                    .put("size_bytes", size.coerceAtLeast(0L))
                if (modMs > 0L) {
                    obj.put("modified_ms", modMs)
                }
                writeJsonResponse(output, 200, obj)
            }
        } catch (_: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", "permission denied")
        } catch (_: FileNotFoundException) {
            writeTextResponse(output, 404, "Not Found", "file not found")
        } catch (e: Exception) {
            if (isMissingDocumentException(e)) {
                writeTextResponse(output, 404, "Not Found", "file not found")
            } else {
                throw e
            }
        }
    }

    private fun handleRead(docUriStr: String?, offset: Long, output: HttpResponse) {
        output.keepAlive = false
        if (docUriStr.isNullOrBlank()) {
            writeTextResponse(output, 400, "Bad Request", "missing doc_uri")
            return
        }
        val docUri = Uri.parse(docUriStr)
        val inputStream = try {
            appContext.contentResolver.openInputStream(docUri)
        } catch (_: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", "permission denied")
            return
        } catch (_: FileNotFoundException) {
            writeTextResponse(output, 404, "Not Found", "file not found")
            return
        } catch (e: Exception) {
            if (isMissingDocumentException(e)) {
                writeTextResponse(output, 404, "Not Found", "file not found")
                return
            }
            throw e
        }

        if (inputStream == null) {
            writeTextResponse(output, 404, "Not Found", "unable to open input stream")
            return
        }

        inputStream.use { stream ->
            var remainingSkip = offset.coerceAtLeast(0L)
            val scratch = ByteArray(256 * 1024)
            while (remainingSkip > 0L) {
                val skipped = stream.skip(remainingSkip)
                if (skipped > 0L) {
                    remainingSkip -= skipped
                } else {
                    val toRead = remainingSkip.coerceAtMost(scratch.size.toLong()).toInt()
                    val n = stream.read(scratch, 0, toRead)
                    if (n <= 0) break
                    remainingSkip -= n.toLong()
                }
            }

            val headers = "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nConnection: close\r\n\r\n"
            output.stream.write(headers.toByteArray(Charsets.US_ASCII))
            while (true) {
                val n = stream.read(scratch)
                if (n <= 0) break
                output.stream.write(scratch, 0, n)
            }
            output.stream.flush()
        }
    }

    private fun isMissingDocumentException(error: Throwable?): Boolean {
        var cur = error
        var depth = 0
        while (cur != null && depth < 8) {
            if (cur is FileNotFoundException) {
                return true
            }
            if (cur is IllegalStateException || cur is IllegalArgumentException) {
                val msg = cur.message ?: ""
                if (msg.contains("FileNotFoundException") || msg.contains("Missing file for ")) {
                    return true
                }
            }
            cur = cur.cause
            depth++
        }
        return false
    }

    private fun readHttpHeaders(input: BufferedInputStream): String? {
        val baos = ByteArrayOutputStream()
        var matched = 0
        while (baos.size() < 64 * 1024) {
            val b = input.read()
            if (b < 0) return null
            baos.write(b)
            matched = when {
                matched == 0 && b == '\r'.code -> 1
                matched == 1 && b == '\n'.code -> 2
                matched == 2 && b == '\r'.code -> 3
                matched == 3 && b == '\n'.code -> 4
                b == '\r'.code -> 1
                else -> 0
            }
            if (matched == 4) {
                return baos.toString(Charsets.UTF_8.name())
            }
        }
        return null
    }

    private fun parseQuery(query: String): Map<String, String> {
        val map = mutableMapOf<String, String>()
        for (pair in query.split('&')) {
            if (pair.isEmpty()) continue
            val eq = pair.indexOf('=')
            val key = if (eq >= 0) pair.substring(0, eq) else pair
            val value = if (eq >= 0) pair.substring(eq + 1) else ""
            map[URLDecoder.decode(key, "UTF-8")] = URLDecoder.decode(value, "UTF-8")
        }
        return map
    }

    private fun writeJsonResponse(output: HttpResponse, code: Int, json: JSONObject) {
        val reason = when (code) {
            200 -> "OK"
            400 -> "Bad Request"
            403 -> "Forbidden"
            404 -> "Not Found"
            409 -> "Conflict"
            501 -> "Not Implemented"
            else -> "Error"
        }
        val body = json.toString().toByteArray(Charsets.UTF_8)
        val conn = if (output.keepAlive) "keep-alive" else "close"
        val headers = "HTTP/1.1 $code $reason\r\nContent-Type: application/json\r\nContent-Length: ${body.size}\r\nConnection: $conn\r\n\r\n"
        output.stream.write(headers.toByteArray(Charsets.US_ASCII))
        output.stream.write(body)
        output.stream.flush()
    }

    private fun writeTextResponse(output: HttpResponse, code: Int, reason: String, text: String) {
        val body = text.toByteArray(Charsets.UTF_8)
        val conn = if (output.keepAlive) "keep-alive" else "close"
        val headers = "HTTP/1.1 $code $reason\r\nContent-Type: text/plain\r\nContent-Length: ${body.size}\r\nConnection: $conn\r\n\r\n"
        output.stream.write(headers.toByteArray(Charsets.US_ASCII))
        output.stream.write(body)
        output.stream.flush()
    }

    // -------------------------------------------------------------------------
    // ADR-0003: Authenticated SAF Receiver Target Endpoints (`/target/*`)
    // -------------------------------------------------------------------------

    private data class ParsedSafRoot(
        val rawUri: String,
        val authority: String,
        val treeUri: Uri,
        val baseDocId: String,
    )

    private data class SafChildEntry(
        val docId: String,
        val name: String,
        val isDir: Boolean,
        val sizeBytes: Long,
        val flags: Int,
    )

    private fun parseSafRoot(rootUriStr: String?): ParsedSafRoot? {
        if (rootUriStr.isNullOrBlank()) return null
        val uri = try {
            Uri.parse(rootUriStr)
        } catch (_: Exception) {
            return null
        }
        val authority = uri.authority ?: return null
        val treeDocId = try {
            DocumentsContract.getTreeDocumentId(uri)
        } catch (_: Exception) {
            return null
        }
        val baseDocId = try {
            DocumentsContract.getDocumentId(uri)
        } catch (_: Exception) {
            treeDocId
        }
        val canonicalTreeUri = DocumentsContract.buildTreeDocumentUri(authority, treeDocId)
        return ParsedSafRoot(
            rawUri = rootUriStr,
            authority = authority,
            treeUri = canonicalTreeUri,
            baseDocId = baseDocId,
        )
    }

    private fun splitSafeRelPath(relPath: String?): List<String>? {
        if (relPath.isNullOrBlank()) return null
        if (relPath.startsWith("/") || relPath.contains('\\') || relPath.contains('\u0000')) {
            return null
        }
        val parts = relPath.split('/')
        if (parts.isEmpty()) return null
        for (p in parts) {
            if (p.isEmpty() || p == "." || p == "..") return null
        }
        return parts
    }

    private fun dirCacheKey(root: ParsedSafRoot, relDir: String): String =
        "${root.rawUri}\u0000$relDir"

    private fun putDirCache(root: ParsedSafRoot, relDir: String, docId: String) {
        if (dirIdCache.size > 2048) {
            dirIdCache.clear()
        }
        dirIdCache[dirCacheKey(root, relDir)] = docId
    }

    private fun findChildByName(root: ParsedSafRoot, parentDocId: String, name: String): SafChildEntry? {
        // Fast O(1) direct document probe for Android's built-in ExternalStorageProvider.
        // ExternalStorageProvider doc IDs are deterministic (`<vol>:<rel>` or `<parent>/<name>`),
        // avoiding O(N) directory enumeration that turns large folders (e.g. 8k files) into O(N^2).
        if (root.authority == "com.android.externalstorage.documents" && parentDocId.contains(':')) {
            val directDocId = if (parentDocId.endsWith(":")) {
                "$parentDocId$name"
            } else {
                "$parentDocId/$name"
            }
            val directUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, directDocId)
            val projection = arrayOf(
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_MIME_TYPE,
                DocumentsContract.Document.COLUMN_SIZE,
                DocumentsContract.Document.COLUMN_FLAGS,
            )
            try {
                val cursor = appContext.contentResolver.query(directUri, projection, null, null, null)
                if (cursor != null) {
                    cursor.use { c ->
                        if (c.moveToFirst()) {
                            val colId = c.getColumnIndex(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
                            val colName = c.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
                            val colMime = c.getColumnIndex(DocumentsContract.Document.COLUMN_MIME_TYPE)
                            val colSize = c.getColumnIndex(DocumentsContract.Document.COLUMN_SIZE)
                            val colFlags = c.getColumnIndex(DocumentsContract.Document.COLUMN_FLAGS)
                            val docId = if (colId >= 0) c.getString(colId) else directDocId
                            val childName = if (colName >= 0) c.getString(colName) else name
                            if (!docId.isNullOrEmpty() && childName == name) {
                                val mime = if (colMime >= 0) c.getString(colMime) ?: "" else ""
                                val size = if (colSize >= 0 && !c.isNull(colSize)) c.getLong(colSize) else 0L
                                val flags = if (colFlags >= 0 && !c.isNull(colFlags)) c.getInt(colFlags) else 0
                                return SafChildEntry(
                                    docId = docId,
                                    name = childName,
                                    isDir = mime == DocumentsContract.Document.MIME_TYPE_DIR,
                                    sizeBytes = size.coerceAtLeast(0L),
                                    flags = flags,
                                )
                            }
                            // Case mismatch or unexpected name on case-insensitive FS: fall through
                        } else {
                            return null
                        }
                    }
                } else {
                    return null
                }
            } catch (se: SecurityException) {
                throw se
            } catch (_: FileNotFoundException) {
                return null
            } catch (_: IllegalArgumentException) {
                // Provider rejected synthesized doc ID; fall through to standard child scan
            }
        }

        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(root.treeUri, parentDocId)
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_FLAGS,
        )
        val cursor = appContext.contentResolver.query(childrenUri, projection, null, null, null)
            ?: return null
        cursor.use { c ->
            val colId = c.getColumnIndex(DocumentsContract.Document.COLUMN_DOCUMENT_ID)
            val colName = c.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
            val colMime = c.getColumnIndex(DocumentsContract.Document.COLUMN_MIME_TYPE)
            val colSize = c.getColumnIndex(DocumentsContract.Document.COLUMN_SIZE)
            val colFlags = c.getColumnIndex(DocumentsContract.Document.COLUMN_FLAGS)
            while (c.moveToNext()) {
                val childName = if (colName >= 0) c.getString(colName) else null
                if (childName == name) {
                    val docId = if (colId >= 0) c.getString(colId) else null
                    if (docId.isNullOrEmpty()) continue
                    val mime = if (colMime >= 0) c.getString(colMime) ?: "" else ""
                    val size = if (colSize >= 0 && !c.isNull(colSize)) c.getLong(colSize) else 0L
                    val flags = if (colFlags >= 0 && !c.isNull(colFlags)) c.getInt(colFlags) else 0
                    return SafChildEntry(
                        docId = docId,
                        name = childName,
                        isDir = mime == DocumentsContract.Document.MIME_TYPE_DIR,
                        sizeBytes = size.coerceAtLeast(0L),
                        flags = flags,
                    )
                }
            }
        }
        return null
    }

    private fun queryDisplayName(docUri: Uri): String? {
        val cursor = appContext.contentResolver.query(
            docUri,
            arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME),
            null,
            null,
            null
        ) ?: return null
        cursor.use { c ->
            if (!c.moveToFirst()) return null
            val idx = c.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
            return if (idx >= 0) c.getString(idx) else null
        }
    }

    private fun resolveExistingDir(root: ParsedSafRoot, dirSegments: List<String>): String? {
        if (dirSegments.isEmpty()) return root.baseDocId
        val fullRel = dirSegments.joinToString("/")
        dirIdCache[dirCacheKey(root, fullRel)]?.let { return it }

        var currentDocId = root.baseDocId
        val prefix = StringBuilder()
        for (seg in dirSegments) {
            if (prefix.isNotEmpty()) prefix.append('/')
            prefix.append(seg)
            val relSoFar = prefix.toString()
            val cached = dirIdCache[dirCacheKey(root, relSoFar)]
            if (cached != null) {
                currentDocId = cached
                continue
            }
            val child = findChildByName(root, currentDocId, seg)
            if (child == null || !child.isDir) return null
            currentDocId = child.docId
            putDirCache(root, relSoFar, currentDocId)
        }
        return currentDocId
    }

    private fun ensureDirPath(root: ParsedSafRoot, dirSegments: List<String>): String {
        if (dirSegments.isEmpty()) return root.baseDocId
        val fullRel = dirSegments.joinToString("/")
        dirIdCache[dirCacheKey(root, fullRel)]?.let { return it }

        // Serialize directory creation across concurrent write workers so two threads never race
        // to create the same subfolder and trigger Android SAF auto-suffixing (`folder (1)`).
        synchronized(dirCreateLock) {
            dirIdCache[dirCacheKey(root, fullRel)]?.let { return it }

            var currentDocId = root.baseDocId
            val prefix = StringBuilder()
            for (seg in dirSegments) {
                if (prefix.isNotEmpty()) prefix.append('/')
                prefix.append(seg)
                val relSoFar = prefix.toString()

                val cached = dirIdCache[dirCacheKey(root, relSoFar)]
                if (cached != null) {
                    currentDocId = cached
                    continue
                }

                val existing = findChildByName(root, currentDocId, seg)
                if (existing != null) {
                    if (!existing.isDir) {
                        throw IllegalStateException("Path component '$seg' is a file, not a directory")
                    }
                    currentDocId = existing.docId
                    putDirCache(root, relSoFar, currentDocId)
                    continue
                }

                val parentUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, currentDocId)
                val createdUri = DocumentsContract.createDocument(
                    appContext.contentResolver,
                    parentUri,
                    DocumentsContract.Document.MIME_TYPE_DIR,
                    seg
                )
                val nextDocId = if (createdUri != null) {
                    DocumentsContract.getDocumentId(createdUri)
                } else {
                    findChildByName(root, currentDocId, seg)?.takeIf { it.isDir }?.docId
                        ?: throw IllegalStateException("Failed to create SAF directory '$seg'")
                }
                currentDocId = nextDocId
                putDirCache(root, relSoFar, currentDocId)
            }
            return currentDocId
        }
    }

    private fun invalidateDirCache(root: ParsedSafRoot, dirSegments: List<String>) {
        if (dirSegments.isEmpty()) return
        val prefix = StringBuilder()
        for (seg in dirSegments) {
            if (prefix.isNotEmpty()) prefix.append('/')
            prefix.append(seg)
            dirIdCache.remove(dirCacheKey(root, prefix.toString()))
        }
    }

    private fun estimateAvailableBytes(root: ParsedSafRoot): Long? {
        return try {
            if (root.authority == "com.android.externalstorage.documents") {
                val vol = root.baseDocId.substringBefore(':')
                val path = when {
                    vol == "primary" -> Environment.getExternalStorageDirectory().absolutePath
                    vol.isNotEmpty() -> "/storage/$vol"
                    else -> null
                }
                if (path != null) {
                    StatFs(path).availableBytes
                } else {
                    null
                }
            } else {
                null
            }
        } catch (_: Exception) {
            null
        }
    }

    private fun handleTargetCheck(rootUriStr: String?, output: HttpResponse) {
        val root = parseSafRoot(rootUriStr)
        if (root == null) {
            writeJsonResponse(
                output,
                200,
                JSONObject()
                    .put("state", "unavailable")
                    .put("writable", false)
                    .put("supports_rename", false)
                    .put("supports_move", false)
                    .put("detail", "invalid root_uri")
            )
            return
        }
        val resolver = appContext.contentResolver
        val persisted = resolver.persistedUriPermissions.firstOrNull { it.uri == root.treeUri }
        val hasRead = persisted?.isReadPermission == true
        val hasWrite = persisted?.isWritePermission == true

        var state = "unavailable"
        var dirCanCreate = false
        var detail = ""
        try {
            val baseDocUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, root.baseDocId)
            val cursor = resolver.query(
                baseDocUri,
                arrayOf(
                    DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                    DocumentsContract.Document.COLUMN_MIME_TYPE,
                    DocumentsContract.Document.COLUMN_FLAGS,
                ),
                null,
                null,
                null
            )
            val ok = cursor?.use { c ->
                if (c.moveToFirst()) {
                    val colFlags = c.getColumnIndex(DocumentsContract.Document.COLUMN_FLAGS)
                    val flags = if (colFlags >= 0 && !c.isNull(colFlags)) c.getInt(colFlags) else 0
                    dirCanCreate = (flags and DocumentsContract.Document.FLAG_DIR_SUPPORTS_CREATE) != 0
                    true
                } else {
                    false
                }
            } ?: false

            state = when {
                !hasRead || !hasWrite -> {
                    detail = "Missing persisted READ|WRITE SAF permission for ${root.treeUri}"
                    "permission_denied"
                }
                ok -> "available"
                else -> {
                    detail = "SAF target directory could not be queried"
                    "unavailable"
                }
            }
        } catch (se: SecurityException) {
            state = "permission_denied"
            detail = se.message ?: "SecurityException querying SAF target"
        } catch (e: Exception) {
            state = "unavailable"
            detail = "${e.javaClass.simpleName}: ${e.message}"
        }

        val isLocalExternalProvider = root.authority == "com.android.externalstorage.documents"
        val writable = state == "available" && hasWrite && (dirCanCreate || isLocalExternalProvider)
        val supportsRename = writable && isLocalExternalProvider
        val supportsMove = writable && isLocalExternalProvider && Build.VERSION.SDK_INT >= Build.VERSION_CODES.N
        val availBytes = if (state == "available") estimateAvailableBytes(root) else null

        val resp = JSONObject()
            .put("state", state)
            .put("writable", writable)
            .put("supports_rename", supportsRename)
            .put("supports_move", supportsMove)
        if (availBytes != null) {
            resp.put("available_bytes", availBytes)
        }
        if (detail.isNotEmpty()) {
            resp.put("detail", detail)
        }
        writeJsonResponse(output, 200, resp)
    }

    private fun handleTargetResolveSubfolder(rootUriStr: String?, name: String?, output: HttpResponse) {
        val root = parseSafRoot(rootUriStr)
        val safeName = name?.trim()
        if (root == null || safeName.isNullOrEmpty() || safeName.contains('/') || safeName.contains('\\') || safeName == "." || safeName == "..") {
            writeTextResponse(output, 400, "Bad Request", "invalid root_uri or subfolder name")
            return
        }
        try {
            val childDocId = ensureDirPath(root, listOf(safeName))
            val childDocUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, childDocId)
            writeJsonResponse(
                output,
                200,
                JSONObject()
                    .put("document_uri", childDocUri.toString())
                    .put("doc_id", childDocId)
            )
        } catch (se: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        } catch (e: Exception) {
            writeTextResponse(output, 500, "Internal Server Error", e.message ?: "resolve_subfolder failed")
        }
    }

    private fun handleTargetStat(rootUriStr: String?, relPath: String?, output: HttpResponse) {
        val root = parseSafRoot(rootUriStr)
        val segments = splitSafeRelPath(relPath)
        if (root == null || segments == null) {
            writeTextResponse(output, 400, "Bad Request", "invalid root_uri or rel_path")
            return
        }
        try {
            val parentDocId = resolveExistingDir(root, segments.dropLast(1))
            if (parentDocId == null) {
                writeTextResponse(output, 404, "Not Found", "not found")
                return
            }
            val entry = findChildByName(root, parentDocId, segments.last())
            if (entry == null) {
                writeTextResponse(output, 404, "Not Found", "not found")
                return
            }
            val docUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, entry.docId)
            writeJsonResponse(
                output,
                200,
                JSONObject()
                    .put("exists", true)
                    .put("is_dir", entry.isDir)
                    .put("byte_len", entry.sizeBytes)
                    .put("document_uri", docUri.toString())
                    .put("flags", entry.flags)
            )
        } catch (se: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        } catch (_: FileNotFoundException) {
            writeTextResponse(output, 404, "Not Found", "not found")
        }
    }

    private fun handleTargetRead(rootUriStr: String?, relPath: String?, offset: Long, output: HttpResponse) {
        output.keepAlive = false
        val root = parseSafRoot(rootUriStr)
        val segments = splitSafeRelPath(relPath)
        if (root == null || segments == null) {
            writeTextResponse(output, 400, "Bad Request", "invalid root_uri or rel_path")
            return
        }
        try {
            val parentDocId = resolveExistingDir(root, segments.dropLast(1))
            if (parentDocId == null) {
                writeTextResponse(output, 404, "Not Found", "not found")
                return
            }
            val entry = findChildByName(root, parentDocId, segments.last())
            if (entry == null || entry.isDir) {
                writeTextResponse(output, 404, "Not Found", "file not found")
                return
            }
            val docUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, entry.docId)
            handleRead(docUri.toString(), offset, output)
        } catch (se: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        }
    }

    private fun drainInput(input: InputStream, bytes: Long): Boolean {
        var remaining = bytes
        val buf = ByteArray(16 * 1024)
        while (remaining > 0L) {
            val n = input.read(buf, 0, remaining.coerceAtMost(buf.size.toLong()).toInt())
            if (n <= 0) return false
            remaining -= n.toLong()
        }
        return true
    }

    private fun handleTargetWrite(
        rootUriStr: String?,
        relPath: String?,
        mimeType: String,
        atomic: Boolean,
        fsync: Boolean,
        replace: Boolean,
        contentLength: Long,
        clientWantsKeepAlive: Boolean,
        input: BufferedInputStream,
        output: HttpResponse,
    ) {
        output.keepAlive = false
        val root = parseSafRoot(rootUriStr)
        val segments = splitSafeRelPath(relPath)
        if (root == null || segments == null || contentLength < 0L) {
            writeTextResponse(output, 400, "Bad Request", "invalid write parameters")
            return
        }
        if (replace && !atomic) {
            output.keepAlive = clientWantsKeepAlive && drainInput(input, contentLength)
            writeTextResponse(output, 501, "Not Implemented", "replace_requires_atomic_rename")
            return
        }

        val resolver = appContext.contentResolver
        val dirSegments = segments.dropLast(1)
        val fileName = segments.last()
        var createdUri: Uri? = null
        try {
            var parentDocId = ensureDirPath(root, dirSegments)
            // Strict non-overwriting guard when replace is false (ADR-0003 D1.2 / ADR-0006 D1)
            if (!replace && findChildByName(root, parentDocId, fileName) != null) {
                output.keepAlive = clientWantsKeepAlive && drainInput(input, contentLength)
                writeTextResponse(output, 409, "Conflict", "target_exists")
                return
            }

            val tempName = if (atomic) {
                ".orcsync_tmp_${UUID.randomUUID().toString().replace("-", "").take(16)}"
            } else {
                fileName
            }
            val createMime = if (atomic) "application/octet-stream" else mimeType
            val parentUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, parentDocId)
            createdUri = try {
                DocumentsContract.createDocument(resolver, parentUri, createMime, tempName)
            } catch (_: FileNotFoundException) {
                null
            }
            // If cached parent directory was deleted externally, evict cache and recreate once.
            if (createdUri == null && dirSegments.isNotEmpty()) {
                invalidateDirCache(root, dirSegments)
                parentDocId = ensureDirPath(root, dirSegments)
                if (!replace && findChildByName(root, parentDocId, fileName) != null) {
                    output.keepAlive = clientWantsKeepAlive && drainInput(input, contentLength)
                    writeTextResponse(output, 409, "Conflict", "target_exists")
                    return
                }
                val refreshedParentUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, parentDocId)
                createdUri = DocumentsContract.createDocument(resolver, refreshedParentUri, createMime, tempName)
            }
            if (createdUri == null) {
                throw IllegalStateException("DocumentsContract.createDocument returned null")
            }

            var totalWritten = 0L
            val bufSize = contentLength.coerceIn(4096L, (256 * 1024).toLong()).toInt()
            val buf = ByteArray(bufSize)
            val pfd = try {
                resolver.openFileDescriptor(createdUri, "rw")
            } catch (_: Exception) {
                null
            }
            if (pfd != null) {
                pfd.use { descriptor ->
                    FileOutputStream(descriptor.fileDescriptor).use { fos ->
                        var remaining = contentLength
                        while (remaining > 0L) {
                            val toRead = remaining.coerceAtMost(buf.size.toLong()).toInt()
                            val n = input.read(buf, 0, toRead)
                            if (n <= 0) {
                                throw IllegalStateException("Unexpected EOF while reading SAF write body")
                            }
                            fos.write(buf, 0, n)
                            totalWritten += n.toLong()
                            remaining -= n.toLong()
                        }
                        fos.flush()
                        if (fsync) {
                            try {
                                descriptor.fileDescriptor.sync()
                            } catch (_: Exception) {
                                // Best-effort sync on providers whose fd doesn't support fsync
                            }
                        }
                    }
                }
            } else {
                val outStream = resolver.openOutputStream(createdUri, "wt")
                    ?: throw IllegalStateException("Unable to open SAF output stream")
                outStream.use { fos ->
                    var remaining = contentLength
                    while (remaining > 0L) {
                        val toRead = remaining.coerceAtMost(buf.size.toLong()).toInt()
                        val n = input.read(buf, 0, toRead)
                        if (n <= 0) {
                            throw IllegalStateException("Unexpected EOF while reading SAF write body")
                        }
                        fos.write(buf, 0, n)
                        totalWritten += n.toLong()
                        remaining -= n.toLong()
                    }
                    fos.flush()
                }
            }

            // Entire request body has been consumed; keep-alive is safe from this point forward.
            val bodyConsumed = totalWritten == contentLength

            var finalUri = createdUri
            if (atomic) {
                // Only delete the verified existing target AFTER the temp file is fully written & flushed.
                if (replace) {
                    val existing = findChildByName(root, parentDocId, fileName)
                    if (existing != null && !existing.isDir) {
                        val existingUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, existing.docId)
                        DocumentsContract.deleteDocument(resolver, existingUri)
                    }
                }
                val renamed = DocumentsContract.renameDocument(resolver, createdUri, fileName)
                    ?: throw IllegalStateException("DocumentsContract.renameDocument returned null")
                finalUri = renamed
                createdUri = renamed
            }

            // Detect Android SAF silent auto-suffixing (e.g. `photo (1).jpg`) on concurrent conflict
            val actualName = queryDisplayName(finalUri)
            if (actualName != null && actualName != fileName) {
                try {
                    DocumentsContract.deleteDocument(resolver, finalUri)
                } catch (_: Exception) {
                }
                output.keepAlive = clientWantsKeepAlive && bodyConsumed
                writeTextResponse(output, 409, "Conflict", "target_exists_auto_suffixed")
                return
            }

            createdUri = null // Committed successfully; do not delete in catch
            output.keepAlive = clientWantsKeepAlive && bodyConsumed
            writeJsonResponse(
                output,
                200,
                JSONObject()
                    .put("document_uri", finalUri.toString())
                    .put("byte_len", totalWritten)
            )
        } catch (se: SecurityException) {
            output.keepAlive = false
            if (createdUri != null) {
                try {
                    DocumentsContract.deleteDocument(resolver, createdUri)
                } catch (_: Exception) {
                }
            }
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        } catch (e: Exception) {
            output.keepAlive = false
            if (createdUri != null) {
                try {
                    DocumentsContract.deleteDocument(resolver, createdUri)
                } catch (_: Exception) {
                }
            }
            writeTextResponse(output, 500, "Internal Server Error", e.message ?: "saf write failed")
        }
    }

    private fun handleTargetMove(
        rootUriStr: String?,
        srcRel: String?,
        dstRel: String?,
        output: HttpResponse,
    ) {
        val root = parseSafRoot(rootUriStr)
        val srcSegs = splitSafeRelPath(srcRel)
        val dstSegs = splitSafeRelPath(dstRel)
        if (root == null || srcSegs == null || dstSegs == null) {
            writeTextResponse(output, 400, "Bad Request", "invalid move parameters")
            return
        }
        val resolver = appContext.contentResolver
        try {
            val srcParentId = resolveExistingDir(root, srcSegs.dropLast(1))
            val srcEntry = srcParentId?.let { findChildByName(root, it, srcSegs.last()) }
            if (srcParentId == null || srcEntry == null || srcEntry.isDir) {
                writeTextResponse(output, 404, "Not Found", "source file not found")
                return
            }
            val dstParentId = ensureDirPath(root, dstSegs.dropLast(1))
            if (findChildByName(root, dstParentId, dstSegs.last()) != null) {
                writeTextResponse(output, 409, "Conflict", "target_exists")
                return
            }

            var currentUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, srcEntry.docId)
            val sameParent = srcParentId == dstParentId
            if (!sameParent) {
                if (Build.VERSION.SDK_INT < Build.VERSION_CODES.N) {
                    writeTextResponse(output, 501, "Not Implemented", "moveDocument requires API 24+")
                    return
                }
                val srcParentUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, srcParentId)
                val dstParentUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, dstParentId)
                currentUri = DocumentsContract.moveDocument(resolver, currentUri, srcParentUri, dstParentUri)
                    ?: run {
                        writeTextResponse(output, 501, "Not Implemented", "moveDocument unsupported")
                        return
                    }
            }
            if (srcSegs.last() != dstSegs.last()) {
                currentUri = DocumentsContract.renameDocument(resolver, currentUri, dstSegs.last())
                    ?: run {
                        writeTextResponse(output, 501, "Not Implemented", "renameDocument unsupported")
                        return
                    }
            }
            writeJsonResponse(
                output,
                200,
                JSONObject().put("document_uri", currentUri.toString())
            )
        } catch (_: UnsupportedOperationException) {
            writeTextResponse(output, 501, "Not Implemented", "provider does not support move")
        } catch (se: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        } catch (e: Exception) {
            writeTextResponse(output, 501, "Not Implemented", e.message ?: "move fallback required")
        }
    }

    private fun handleTargetDeleteFile(rootUriStr: String?, relPath: String?, output: HttpResponse) {
        val root = parseSafRoot(rootUriStr)
        val segments = splitSafeRelPath(relPath)
        if (root == null || segments == null) {
            writeTextResponse(output, 400, "Bad Request", "invalid delete parameters")
            return
        }
        try {
            val parentDocId = resolveExistingDir(root, segments.dropLast(1))
            val entry = parentDocId?.let { findChildByName(root, it, segments.last()) }
            if (entry == null) {
                writeJsonResponse(output, 200, JSONObject().put("deleted", false))
                return
            }
            if (entry.isDir) {
                writeTextResponse(output, 400, "Bad Request", "path is a directory")
                return
            }
            val docUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, entry.docId)
            val deleted = DocumentsContract.deleteDocument(appContext.contentResolver, docUri)
            writeJsonResponse(output, 200, JSONObject().put("deleted", deleted))
        } catch (se: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        } catch (_: FileNotFoundException) {
            writeJsonResponse(output, 200, JSONObject().put("deleted", false))
        }
    }

    private fun handleTargetDeleteEmptyDir(rootUriStr: String?, relPath: String?, output: HttpResponse) {
        val root = parseSafRoot(rootUriStr)
        val segments = splitSafeRelPath(relPath)
        if (root == null || segments == null) {
            writeTextResponse(output, 400, "Bad Request", "invalid delete_empty_dir parameters")
            return
        }
        try {
            val parentDocId = resolveExistingDir(root, segments.dropLast(1))
            val entry = parentDocId?.let { findChildByName(root, it, segments.last()) }
            if (entry == null) {
                dirIdCache.remove(dirCacheKey(root, segments.joinToString("/")))
                writeJsonResponse(output, 200, JSONObject().put("deleted", false))
                return
            }
            if (!entry.isDir) {
                writeTextResponse(output, 400, "Bad Request", "path is not a directory")
                return
            }
            val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(root.treeUri, entry.docId)
            val hasChildren = appContext.contentResolver.query(
                childrenUri,
                arrayOf(DocumentsContract.Document.COLUMN_DOCUMENT_ID),
                null,
                null,
                null
            )?.use { it.moveToFirst() } ?: true
            if (hasChildren) {
                writeTextResponse(output, 409, "Conflict", "directory_not_empty")
                return
            }
            val docUri = DocumentsContract.buildDocumentUriUsingTree(root.treeUri, entry.docId)
            val deleted = DocumentsContract.deleteDocument(appContext.contentResolver, docUri)
            dirIdCache.remove(dirCacheKey(root, segments.joinToString("/")))
            writeJsonResponse(output, 200, JSONObject().put("deleted", deleted))
        } catch (se: SecurityException) {
            writeTextResponse(output, 403, "Forbidden", se.message ?: "permission denied")
        } catch (_: FileNotFoundException) {
            dirIdCache.remove(dirCacheKey(root, segments.joinToString("/")))
            writeJsonResponse(output, 200, JSONObject().put("deleted", false))
        }
    }
}
