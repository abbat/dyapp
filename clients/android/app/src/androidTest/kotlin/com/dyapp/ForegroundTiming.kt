package com.dyapp

import android.os.SystemClock
import android.util.Log
import java.io.File

internal class ForegroundTiming {
    fun mark(event: String) {
        Log.i(TAG, "$event ns=${SystemClock.elapsedRealtimeNanos()}")
    }

    fun awaitPersisted(owner: Opened.Ready, peerId: String, text: String) {
        val directory = RustBridge.withKey(owner) { dir, _ -> File(dir) }
        MailStorageSignal(directory).use { signal ->
            PeerTransition("persisted timing evidence").awaitSignal(
                ready = {
                    val found = RustBridge.withChats(owner) { session ->
                        session.chatHistory(peerId).messages.any { it.text == text }
                    }
                    if (found) mark("persisted")
                    found
                },
                advance = signal::await,
            )
        }
    }

    private companion object {
        const val TAG = "DYAPP_UI_TIMING"
    }
}
