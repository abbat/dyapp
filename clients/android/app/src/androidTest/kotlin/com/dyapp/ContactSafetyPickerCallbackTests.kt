package com.dyapp

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.LocalActivityResultRegistryOwner
import androidx.activity.result.ActivityResultRegistry
import androidx.activity.result.ActivityResultRegistryOwner
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.core.app.ActivityOptionsCompat
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ContactVerificationState
import uniffi.dyapp.IdentityKey
import uniffi.dyapp.safetyQrMatrix
import uniffi.dyapp.safetyQrPayload
import java.io.File
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList

/** Runs the screen and decoder with real activity results delivered by the fixture. */
class ContactSafetyPickerCallbackTests {
    @get:Rule
    val compose = createComposeRule()

    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val registry = SafetyPickerRegistry()

    @Test
    fun selectedImagesGiveDistinctPassiveResultsInEnglish() = checkSelectedImages("en")

    @Test
    fun selectedImagesGiveDistinctPassiveResultsInRussian() = checkSelectedImages("ru")

    @Test
    fun aResultForTheRetiredScreenCannotReachTheNextContact() {
        NativeSlotFixture().use { slots ->
            val owner = slots.slots.create()
            val oldPeer = IdentityKey.generate().use { it.peerId() }
            val newPeer = IdentityKey.generate().use { it.peerId() }
            val feed = ChatFeed(owner)
            var shownPeer by mutableStateOf<String?>(oldPeer)
            compose.setContent {
                MaterialTheme {
                    CompositionLocalProvider(LocalActivityResultRegistryOwner provides registry) {
                        shownPeer?.let { ContactSafetyScreen(feed, it) { shownPeer = null } }
                    }
                }
            }

            val retired = launchPicker()
            compose.awaitNode(hasTestTag("safety-back")).performScrollTo().performClick()
            compose.onNodeWithTag("contact-safety").assertDoesNotExist()
            compose.runOnIdle { shownPeer = newPeer }
            val active = launchPicker()
            assertNotEquals(retired, active)
            receiveAfterNavigation(owner, newPeer, retired, active)
        }
    }

    private fun receiveAfterNavigation(owner: Opened.Ready, peer: String, retired: Int, active: Int) {
        val payload = checkNotNull(safetyQrPayload(peer, owner.peerId))
        withImage(payload) { image ->
            deliver(retired, image)
            compose.onNodeWithTag("safety-scan-result").assertDoesNotExist()
            deliver(active, image)
            compose.awaitNode(hasTestTag("safety-scan-result") and hasText(context.getString(R.string.safety_match)))
                .performScrollTo()
                .assertIsDisplayed()
            val status = RustBridge.withChats(owner) { it.contactVerification(peer) }
            assertEquals(ContactVerificationState(verified = false, newDevice = false), status)
        }
    }

    private fun checkSelectedImages(language: String) {
        NativeSlotFixture().use { fixture ->
            val owner = fixture.slots.create()
            val peer = IdentityKey.generate().use { it.peerId() }
            val other = IdentityKey.generate().use { it.peerId() }
            val localized = showSafety(owner, peer, language)
            val matching = checkNotNull(safetyQrPayload(peer, owner.peerId))
            val foreign = checkNotNull(safetyQrPayload(peer, other))
            val invalid = matching.copyOf().apply { this[0] = 0x7f }
            for ((bytes, label, name) in listOf(
                Triple(foreign, R.string.safety_foreign, "foreign"),
                Triple(matching, R.string.safety_match, "matched"),
                Triple(invalid, R.string.safety_invalid, "invalid"),
            )) {
                deliverImage(bytes)
                compose.awaitNode(hasTestTag("safety-scan-result") and hasText(localized.getString(label)))
                    .performScrollTo()
                    .assertIsDisplayed()
                val status = RustBridge.withChats(owner) { it.contactVerification(peer) }
                assertEquals(ContactVerificationState(verified = false, newDevice = false), status)
                captureResult(language, name)
            }
        }
    }

    private fun showSafety(owner: Opened.Ready, peer: String, language: String): Context {
        val configuration = Configuration(context.resources.configuration).apply {
            setLocale(Locale.forLanguageTag(language))
        }
        val localized = context.createConfigurationContext(configuration)
        val feed = ChatFeed(owner)
        compose.setContent {
            CompositionLocalProvider(LocalActivityResultRegistryOwner provides registry) {
                LocalizedTestContext(localized, fontScale = 2f) {
                    CaptureSafetyScreen(feed, peer)
                }
            }
        }
        return localized
    }

    private fun captureResult(language: String, result: String) {
        val image = compose.onNodeWithTag("safety-callback-capture").captureToImage().asAndroidBitmap()
        try {
            File(context.filesDir, "contact-safety-$result-$language.png").outputStream().use {
                check(image.compress(Bitmap.CompressFormat.PNG, 100, it))
            }
        } finally {
            image.recycle()
        }
    }

    private fun deliverImage(payload: ByteArray) = withImage(payload) { image ->
        deliver(launchPicker(), image)
        // The picker is re-enabled only after the actual decoder finished consuming the URI.
        compose.awaitNode(hasTestTag("safety-scan") and isEnabled())
    }

    private fun launchPicker(): Int {
        val previousCount = registry.requests.size
        compose.awaitNode(hasTestTag("safety-scan") and isEnabled()).performScrollTo().performClick()
        compose.waitUntil(CHECK_WAIT_MS) { registry.requests.size > previousCount }
        return registry.requests.last()
    }

    private fun deliver(request: Int, image: File) {
        compose.runOnIdle {
            registry.dispatchResult(request, Activity.RESULT_OK, Intent().setData(Uri.fromFile(image)))
        }
    }

    private fun withImage(payload: ByteArray, use: (File) -> Unit) {
        val image = File.createTempFile("contact-safety-picker-", ".png", context.cacheDir)
        try {
            image.outputStream().use { writeSafetyQrPng(it, checkNotNull(safetyQrMatrix(payload))) }
            use(image)
        } finally {
            check(image.delete())
        }
    }
}

@Composable
private fun CaptureSafetyScreen(feed: ChatFeed, peer: String) {
    MaterialTheme {
        Box(Modifier.fillMaxSize().testTag("safety-callback-capture")) {
            ContactSafetyScreen(feed, peer) {}
        }
    }
}

internal class SafetyPickerRegistry : ActivityResultRegistry(), ActivityResultRegistryOwner {
    override val activityResultRegistry: ActivityResultRegistry
        get() = this

    val requests = CopyOnWriteArrayList<Int>()

    override fun <I, O> onLaunch(
        requestCode: Int,
        contract: ActivityResultContract<I, O>,
        input: I,
        options: ActivityOptionsCompat?
    ) {
        require(contract is PickVisualMedia)
        requests.add(requestCode)
    }
}
