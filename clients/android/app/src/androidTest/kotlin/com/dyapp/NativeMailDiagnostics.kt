package com.dyapp

import android.util.Log
import uniffi.dyapp.MobileMailDiagnostics
import uniffi.dyapp.enableMailDiagnostics

internal object NativeMailDiagnostics : MobileMailDiagnostics {
    @Volatile
    private var observer: ((String) -> Unit)? = null

    fun <T> observe(record: (String) -> Unit, run: () -> T): T {
        enable()
        observer = record
        return try {
            run()
        } finally {
            observer = null
        }
    }

    fun enable() {
        enableMailDiagnostics(this)
    }

    override fun record(line: String) {
        Log.i("DYAPP_MAIL_STAGE", line)
        observer?.invoke(line)
    }
}
