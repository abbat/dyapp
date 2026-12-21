package com.dyapp

import android.app.job.JobScheduler
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.Log
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** This probe owns the Wi-Fi network of the isolated lifecycle emulator. */
@SdkSuppress(maxSdkVersion = 31)
class MailNetworkValidationTests {
    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val context get() = instrumentation.targetContext
    private val connectivity get() = context.getSystemService(ConnectivityManager::class.java)

    @Test
    fun stockNetworkProbeControlsMailJobConnectivity() {
        assumeTrue(InstrumentationRegistry.getArguments().getString("workerMailNetwork") == "true")
        val job = checkNotNull(context.getSystemService(JobScheduler::class.java).getPendingJob(MAIL_JOB_ID))
        check(job.service.className == MailJob::class.java.name && job.isPeriodic && job.isPersisted)
        WifiConnection(connectivity).use { wifi ->
            wifi.await(connected = true)
            MailValidationEndpoint().use { endpoint ->
                withProbeSettings(endpoint.url, wifi) {
                    reconnectWifi(wifi)
                    checkProbeResults(endpoint, checkNotNull(job.requiredNetwork))
                }
            }
        }
    }

    private fun checkProbeResults(endpoint: MailValidationEndpoint, required: NetworkRequest) {
        Registration(connectivity, required).use { registration ->
            // The second probe demonstrates that NetworkMonitor processed the first rejection.
            endpoint.awaitReplies(503, count = 2)
            check(registration.validated.isEmpty()) { "A rejected fixture unexpectedly validated a network" }
            val rejected = awaitMailConnectivity(expected = false)
            Log.i(TAG, "rejected HTTP=503 job=$MAIL_JOB_ID constraints=$rejected")

            endpoint.acceptProbes()
            endpoint.awaitReplies(204, count = 1)
            checkNotNull(registration.validated.poll(60, TimeUnit.SECONDS)) {
                "No network matched the production MailJob request after the fixture's HTTP 204"
            }
            val accepted = awaitMailConnectivity(expected = true)
            Log.i(TAG, "accepted HTTP=204 job=$MAIL_JOB_ID constraints=$accepted")
        }
    }

    private fun withProbeSettings(url: String, wifi: WifiConnection, probe: () -> Unit) {
        val settings = mapOf(
            "test_url_expiration_time" to (System.currentTimeMillis() + 300_000).toString(),
            "test_captive_portal_http_url" to url,
            "captive_portal_use_https" to "0",
        )
        val originals = settings.keys.associateWith { shell("device_config get connectivity $it") }
        check(originals.values.all(restorableValue::matches)) {
            "The isolated AVD has unexpected NetworkMonitor settings"
        }
        try {
            settings.forEach { (key, value) ->
                shell("device_config put connectivity $key $value")
                check(shell("device_config get connectivity $key") == value) { "Could not set $key" }
            }
            probe()
        } finally {
            restoreProbeSettings(originals)
            reconnectWifi(wifi)
        }
    }

    private fun restoreProbeSettings(originals: Map<String, String>) {
        originals.forEach { (key, value) ->
            if (value == "null") {
                shell("device_config delete connectivity $key")
            } else {
                shell("device_config put connectivity $key $value")
            }
        }
        check(originals.all { (key, value) -> shell("device_config get connectivity $key") == value }) {
            "Could not restore NetworkMonitor configuration"
        }
    }

    private fun reconnectWifi(wifi: WifiConnection) {
        shell("svc wifi disable")
        try {
            wifi.await(connected = false)
        } finally {
            shell("svc wifi enable")
        }
        wifi.await(connected = true)
    }

    private fun awaitMailConnectivity(expected: Boolean): String {
        val deadline = SystemClock.elapsedRealtime() + 15_000
        var state: String
        do {
            val dump = shell("dumpsys -t 5 jobscheduler ${context.packageName}")
            val job = dump.lineSequence().dropWhile { !jobHeader.matches(it.trim()) }.drop(1)
                .takeWhile { !it.trimStart().startsWith("JOB #") }
            state = job.firstOrNull { it.trimStart().startsWith("Satisfied constraints:") }?.trim().orEmpty()
            if (state.isNotEmpty() && state.contains("CONNECTIVITY") == expected) return state
        } while (SystemClock.elapsedRealtime() < deadline)
        error("Production MailJob did not report connectivity=$expected: $state")
    }

    private fun shell(command: String): String =
        ParcelFileDescriptor.AutoCloseInputStream(instrumentation.uiAutomation.executeShellCommand(command))
            .bufferedReader()
            .use { it.readText().trim() }

    private class WifiConnection(private val manager: ConnectivityManager) : AutoCloseable {
        private val changes = LinkedBlockingQueue<Boolean>()
        private val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) {
                changes.offer(true)
            }

            override fun onLost(network: Network) {
                changes.offer(false)
            }
        }

        init {
            val wifi = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI).build()
            manager.registerNetworkCallback(wifi, callback)
        }

        fun await(connected: Boolean) {
            val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(30)
            do {
                val event = changes.poll(deadline - System.nanoTime(), TimeUnit.NANOSECONDS)
                check(event != null) { "Wi-Fi did not report connected=$connected" }
            } while (event != connected)
        }

        override fun close() {
            manager.unregisterNetworkCallback(callback)
        }
    }

    private class Registration(
        private val manager: ConnectivityManager,
        request: NetworkRequest,
    ) : AutoCloseable {
        val validated = LinkedBlockingQueue<Network>()
        private val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
                if (capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
                    capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
                ) {
                    validated.offer(network)
                }
            }
        }

        init {
            manager.registerNetworkCallback(request, callback)
        }

        override fun close() {
            manager.unregisterNetworkCallback(callback)
        }
    }

    private companion object {
        const val TAG = "DyappMailNetwork"
        val restorableValue = Regex("""[A-Za-z0-9._:/-]+""")
        val jobHeader = Regex("""JOB #\S+/$MAIL_JOB_ID:.* com\.dyapp/\.MailJob""")
    }
}
