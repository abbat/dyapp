package com.dyapp

import android.app.Activity
import android.app.Instrumentation
import android.app.Notification
import android.content.Intent
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.MobileUpdateDelivery
import uniffi.dyapp.MobileUpdateOffer
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

class UpdateNotificationTests {
    private val offer = MobileUpdateOffer(
        "2.0.0",
        MobileUpdateDelivery.PACKAGE,
        "https://github.com/abbat/dyapp/releases/tag/v2.0.0"
    )

    @Test
    fun updateNoticeHasItsOwnChannelAndImmutableInformationAction() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val notice = updateNotification(context, offer)
        assertNotEquals(MAIL_NOTICE_ID, UPDATE_NOTICE_ID)
        assertEquals(UPDATE_NOTICE_CHANNEL, notice.channelId)
        assertTrue(checkNotNull(notice.contentIntent).isImmutable)
        assertTrue(checkNotNull(notice.contentIntent).isActivity)
        assertEquals(
            context.getString(R.string.update_available_badge, offer.version),
            notice.extras.getCharSequence(Notification.EXTRA_TEXT)
        )
        assertEquals(Notification.VISIBILITY_PRIVATE, notice.visibility)
        val public = checkNotNull(notice.publicVersion)
        assertEquals(context.getString(R.string.app_name), public.extras.getString(Notification.EXTRA_TITLE))
        assertNull(public.extras.getCharSequence(Notification.EXTRA_TEXT))
    }

    @Test
    fun tapUsesExactlyTheCorePageWithoutAnInstallerOrIdentityPayload() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val tap = updateNotificationIntent(context, offer)
        val component = checkNotNull(tap.component)
        assertEquals(UpdateReleaseActivity::class.java.name, component.className)
        assertEquals(context.packageName, component.packageName)
        assertEquals(false, context.packageManager.getActivityInfo(component, 0).exported)
        assertEquals(setOf(UPDATE_RELEASE_PAGE), tap.extras?.keySet())
        assertNull(tap.data)

        val browser = checkNotNull(browserIntentForUpdate(tap.getStringExtra(UPDATE_RELEASE_PAGE)))
        assertEquals(Intent.ACTION_VIEW, browser.action)
        assertEquals(offer.releasePage, browser.dataString)
        assertEquals(setOf(Intent.CATEGORY_BROWSABLE), browser.categories)
        assertNull(browser.type)
        assertNull(browser.extras)
    }

    @Test
    fun notificationPendingIntentHandsTheReleasePageToTheBrowser() {
        val instrumentation = InstrumentationRegistry.getInstrumentation()
        val tap = checkNotNull(updateNotification(instrumentation.targetContext, offer).contentIntent)
        val launches = LinkedBlockingQueue<Intent>(1)
        val browser = object : Instrumentation.ActivityMonitor() {
            override fun onStartActivity(intent: Intent): Instrumentation.ActivityResult? {
                if (intent.action != Intent.ACTION_VIEW) return null
                launches.offer(Intent(intent))
                return Instrumentation.ActivityResult(Activity.RESULT_CANCELED, null)
            }
        }
        instrumentation.addMonitor(browser)
        try {
            tap.send()
            val opened = checkNotNull(launches.poll(15, TimeUnit.SECONDS)) {
                "Notification tap did not launch a browser intent"
            }
            assertEquals(offer.releasePage, opened.dataString)
            assertEquals(setOf(Intent.CATEGORY_BROWSABLE), opened.categories)
        } finally {
            instrumentation.removeMonitor(browser)
        }
    }

    @Test
    fun onlyCanonicalStableReleasePagesCanReachTheBrowser() {
        for (page in listOf(
            null,
            "https://example.com/abbat/dyapp/releases/tag/v2.0.0",
            "https://github.com/other/dyapp/releases/tag/v2.0.0",
            "${offer.releasePage}?next=1",
            "${offer.releasePage}/",
            "${offer.releasePage}-beta",
            "https://github.com/abbat/dyapp/releases/tag/v02.0.0",
            "https://github.com/abbat/dyapp/releases/tag/v4294967296.0.0",
        )) {
            assertNull(page, browserIntentForUpdate(page))
        }
    }
}
