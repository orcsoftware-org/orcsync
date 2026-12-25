package com.orcsync.orcsync_app

import android.content.Context
import android.database.ContentObserver
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import android.provider.MediaStore
import io.flutter.plugin.common.EventChannel

/**
 * Debounced Android [ContentObserver] for active SAF source tree URIs and external MediaStore
 * changes (ADR-0008 Phase 5).
 *
 * Registered ONLY while at least one active outgoing SAF source URI is configured and a Dart
 * listener is attached; unconditionally unregistered when no URIs are watched or the activity is
 * destroyed so idle battery drain is zero.
 */
class SourceChangeObserver(
    private val context: Context,
    private val debounceMs: Long = 2500L,
) {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val observers = mutableListOf<ContentObserver>()
    private val pendingHints = linkedSetOf<String>()
    private var watchedUris: List<String> = emptyList()
    private var eventSink: EventChannel.EventSink? = null
    private var debounceScheduled = false

    private val flushRunnable = Runnable {
        debounceScheduled = false
        val sink = eventSink ?: run {
            pendingHints.clear()
            return@Runnable
        }
        val toEmit = pendingHints.toList()
        pendingHints.clear()
        for (hint in toEmit) {
            try {
                sink.success(hint)
            } catch (_: Exception) {
            }
        }
    }

    fun setEventSink(sink: EventChannel.EventSink?) {
        mainHandler.post {
            eventSink = sink
            if (sink == null) {
                unregisterAll()
            } else {
                reregisterObservers()
            }
        }
    }

    fun setWatchedUris(uris: List<String>) {
        val cleaned = uris
            .map { it.trim() }
            .filter { it.startsWith("content://", ignoreCase = true) }
            .distinct()
        mainHandler.post {
            if (watchedUris == cleaned) return@post
            watchedUris = cleaned
            reregisterObservers()
        }
    }

    fun dispose() {
        mainHandler.post {
            eventSink = null
            watchedUris = emptyList()
            unregisterAll()
        }
    }

    private fun scheduleHint(hint: String) {
        pendingHints.add(hint)
        if (debounceScheduled) {
            mainHandler.removeCallbacks(flushRunnable)
        }
        debounceScheduled = true
        mainHandler.postDelayed(flushRunnable, debounceMs)
    }

    private fun unregisterAll() {
        mainHandler.removeCallbacks(flushRunnable)
        debounceScheduled = false
        pendingHints.clear()
        val resolver = context.contentResolver
        for (obs in observers) {
            try {
                resolver.unregisterContentObserver(obs)
            } catch (_: Exception) {
            }
        }
        observers.clear()
    }

    private fun reregisterObservers() {
        unregisterAll()
        if (eventSink == null || watchedUris.isEmpty()) return
        val resolver = context.contentResolver

        // 1. Register a ContentObserver for each active SAF source tree URI.
        for (rawUri in watchedUris) {
            val observeUri = try {
                val parsed = Uri.parse(rawUri)
                val treeDocId = DocumentsContract.getTreeDocumentId(parsed)
                DocumentsContract.buildChildDocumentsUriUsingTree(parsed, treeDocId)
            } catch (_: Exception) {
                try {
                    Uri.parse(rawUri)
                } catch (_: Exception) {
                    null
                }
            } ?: continue

            val obs = object : ContentObserver(mainHandler) {
                override fun onChange(selfChange: Boolean) {
                    scheduleHint(rawUri)
                }

                override fun onChange(selfChange: Boolean, uri: Uri?) {
                    scheduleHint(rawUri)
                }
            }
            try {
                resolver.registerContentObserver(observeUri, true, obs)
                observers.add(obs)
            } catch (_: Exception) {
            }
        }

        // 2. Also observe external MediaStore so new Camera/Download/Screenshot files
        //    trigger a debounced refresh even on OEMs whose SAF provider stays silent.
        val mediaObs = object : ContentObserver(mainHandler) {
            override fun onChange(selfChange: Boolean) {
                scheduleHint("media_store")
            }

            override fun onChange(selfChange: Boolean, uri: Uri?) {
                scheduleHint("media_store")
            }
        }
        try {
            resolver.registerContentObserver(
                MediaStore.Files.getContentUri("external"),
                true,
                mediaObs,
            )
            observers.add(mediaObs)
        } catch (_: Exception) {
        }
    }
}
