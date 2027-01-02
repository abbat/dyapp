package com.dyapp

import android.os.Build

internal const val MIN_ANDROID_API = 31

internal fun requireSupportedAndroid(api: Int?) {
    check(api != null && api >= MIN_ANDROID_API) { "Android 12 (API 31) is required" }
}

internal fun requireSupportedAndroid() {
    requireSupportedAndroid(Build.VERSION.SDK_INT)
}
