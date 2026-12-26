package com.dyapp

import java.util.concurrent.atomic.AtomicInteger

internal class DeviceOwnerAuthenticationFixture {
    val requests = AtomicInteger()
    var automatic = true
    private var pending: Pair<() -> Unit, () -> Unit>? = null

    val prompt = DeviceOwnerPrompt { onSuccess, onFailure ->
        requests.incrementAndGet()
        if (automatic) onSuccess() else pending = onSuccess to onFailure
    }

    fun succeed() {
        val callback = checkNotNull(pending)
        pending = null
        callback.first()
    }

    fun refuse() {
        val callback = checkNotNull(pending)
        pending = null
        callback.second()
    }
}
