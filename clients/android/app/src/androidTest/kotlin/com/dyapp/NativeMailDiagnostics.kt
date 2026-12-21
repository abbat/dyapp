package com.dyapp

import android.util.Log
import uniffi.dyapp.MobileMailDiagnostics
import uniffi.dyapp.enableMailDiagnostics

internal object NativeMailDiagnostics : MobileMailDiagnostics {
    fun enable() {
        enableMailDiagnostics(this)
    }

    override fun record(line: String) {
        Log.i("DYAPP_MAIL_STAGE", line)
    }
}
