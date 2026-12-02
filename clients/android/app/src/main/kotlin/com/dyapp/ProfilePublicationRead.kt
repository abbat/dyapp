package com.dyapp

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.withContext
import uniffi.dyapp.ProfilePublicationReview

internal data class ReviewedPublication(val review: ProfilePublicationReview, val draft: ProfileDraft)

/** Keep the exact native review alive while it is displayed for confirmation. */
@Composable
internal fun rememberPublicationReview(opened: Opened.Ready): State<Result<ReviewedPublication>?> {
    val result = remember(opened) { mutableStateOf<Result<ReviewedPublication>?>(null) }
    LaunchedEffect(opened) {
        try {
            withNativeResource({ RustBridge.withChats(opened) { it.profilePublicationReview() } }) { review ->
                val draft = withContext(Dispatchers.IO) { review.draft().draft() }
                result.value = Result.success(ReviewedPublication(review, draft))
                awaitCancellation()
            }
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (error: Exception) {
            result.value = Result.failure(error)
        }
    }
    return result
}
