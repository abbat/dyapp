package com.dyapp

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore.Images.Media
import android.provider.MediaStore.MediaColumns
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.filters.SdkSuppress
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.dyapp.ContactVerificationState
import uniffi.dyapp.IdentityKey
import uniffi.dyapp.MobileQrMatrix
import uniffi.dyapp.safetyQrMatrix
import uniffi.dyapp.safetyQrPayload
import java.util.UUID

private const val PICKER_ALBUM = "DYAppSafety"

/** The API 31/default runner has SDK extension 1 and uses AOSP DocumentsUI. */
@SdkSuppress(maxSdkVersion = 31)
class ContactSafetySystemPickerTests {
    @get:Rule
    val compose = createComposeRule()

    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @Test
    fun selectingAnImageFromDocumentsUiLeavesTheContactUnverified() =
        selectThroughDocumentsUi(R.string.safety_match) { owner, peer ->
            arrayOf(safetyImage(peer, owner))
        }

    @Test
    fun aForeignImageShowsThePairMismatch() =
        selectThroughDocumentsUi(R.string.safety_foreign) { _, peer ->
            val other = IdentityKey.generate().use { it.peerId() }
            arrayOf(safetyImage(peer, other))
        }

    @Test
    fun aMalformedImageIsRejected() =
        selectThroughDocumentsUi(R.string.safety_invalid) { owner, peer ->
            val payload = checkNotNull(safetyQrPayload(peer, owner)).apply { this[0] = 0x7f }
            arrayOf(checkNotNull(safetyQrMatrix(payload)))
        }

    @Test
    fun anImageWithTwoCodesIsRejected() =
        selectThroughDocumentsUi(R.string.safety_invalid) { owner, peer ->
            val other = IdentityKey.generate().use { it.peerId() }
            arrayOf(safetyImage(peer, owner), safetyImage(peer, other))
        }

    private fun selectThroughDocumentsUi(expected: Int, images: (String, String) -> Array<MobileQrMatrix>) {
        val request = PickVisualMediaRequest(PickVisualMedia.ImageOnly)
        assertEquals(Intent.ACTION_OPEN_DOCUMENT, PickVisualMedia().createIntent(context, request).action)
        NativeSlotFixture().use { slots ->
            val owner = slots.slots.create()
            val peer = IdentityKey.generate().use { it.peerId() }
            val feed = ChatFeed(owner)
            compose.setContent {
                MaterialTheme { ContactSafetyScreen(feed, peer) {} }
            }

            PickerFixtureImage(context, *images(owner.peerId, peer)).use { image ->
                AppLockSystemPrompt("com.android.documentsui").use { picker ->
                    compose.awaitNode(hasTestTag("safety-scan") and isEnabled()).performScrollTo().performClick()
                    picker.selectImage(PICKER_ALBUM, image.name)
                }
                val result = context.getString(expected)
                compose.awaitNode(hasTestTag("safety-scan-result") and hasText(result))
                    .performScrollTo()
                    .assertIsDisplayed()
            }
            val status = RustBridge.withChats(owner) { it.contactVerification(peer) }
            assertEquals(ContactVerificationState(verified = false, newDevice = false), status)
        }
    }
}

private fun safetyImage(peer: String, owner: String): MobileQrMatrix =
    checkNotNull(safetyQrMatrix(checkNotNull(safetyQrPayload(peer, owner))))

private fun AppLockSystemPrompt.selectImage(album: String, name: String) {
    clickDescription("Show roots")
    clickItem("Images")
    clickItem(album)
    awaitNamedNode("breadcrumb_text", album)
    await("DocumentsUI view mode") { node("sub_menu_list") != null || node("sub_menu_grid") != null }
    if (node("sub_menu_list") != null) {
        click("sub_menu_list")
        awaitNode("sub_menu_grid")
    }
    clickItem(name)
}

private class PickerFixtureImage(context: Context, vararg matrices: MobileQrMatrix) : AutoCloseable {
    val name = "dyapp-safety-${UUID.randomUUID().toString().take(8)}.png"
    private val resolver = context.contentResolver
    private val uri: Uri

    init {
        val values = ContentValues().apply {
            put(MediaColumns.DISPLAY_NAME, name)
            put(MediaColumns.MIME_TYPE, "image/png")
            put(MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/$PICKER_ALBUM")
            put(MediaColumns.IS_PENDING, 1)
        }
        uri = checkNotNull(resolver.insert(Media.EXTERNAL_CONTENT_URI, values))
        try {
            checkNotNull(resolver.openOutputStream(uri)).use { writeSafetyQrPng(it, *matrices) }
            val ready = ContentValues().apply { put(MediaColumns.IS_PENDING, 0) }
            check(resolver.update(uri, ready, null, null) == 1)
        } catch (failure: Exception) {
            close()
            throw failure
        }
    }

    override fun close() {
        resolver.delete(uri, null, null)
    }
}
