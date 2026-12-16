package com.dyapp

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.Bundle
import androidx.core.net.toUri

internal const val UPDATE_RELEASE_PAGE = "com.dyapp.update.RELEASE_PAGE"
private const val RELEASE_PREFIX = "https://github.com/abbat/dyapp/releases/tag/v"
private val stableVersion = Regex("(0|[1-9][0-9]{0,9})\\.(0|[1-9][0-9]{0,9})\\.(0|[1-9][0-9]{0,9})")

/** Admit only the canonical stable release page format produced by the shared core. */
internal fun browserIntentForUpdate(page: String?): Intent? {
    val canonicalPage = page?.takeIf { it.startsWith(RELEASE_PREFIX) } ?: return null
    val version = stableVersion.matchEntire(canonicalPage.removePrefix(RELEASE_PREFIX))
    return if (version?.groupValues?.drop(1)?.all { it.toUIntOrNull() != null } == true) {
        Intent(Intent.ACTION_VIEW, canonicalPage.toUri()).addCategory(Intent.CATEGORY_BROWSABLE)
    } else {
        null
    }
}

/** Opens the official release page from the immutable update notification. */
class UpdateReleaseActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        try {
            if (savedInstanceState == null) {
                browserIntentForUpdate(intent.getStringExtra(UPDATE_RELEASE_PAGE))?.let(::startActivity)
            }
        } catch (_: ActivityNotFoundException) {
            // No browser is available to display the release page.
        } finally {
            finish()
        }
    }
}
