package com.dyapp

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import uniffi.dyapp.ProfilePublished

/** One screen owner's typed inputs and the exact input snapshot last persisted. UI thread only. */
internal class ProfileEditor(saved: ProfileDraft, lang: String) {
    val values = mutableStateMapOf<String, Int>().apply { putAll(saved.values) }
    val birth = BirthInputs(saved.values, saved.about, saved.seeking)
    val name = mutableStateOf(saved.name)
    val place = PlaceInputs(saved.country, saved.values[PLACE], placeText(saved.country, saved.values[PLACE], lang))
    val interests = mutableStateOf(saved.interests.orEmpty())
    private var savedInterestInput = interests.value
    private val edits get() = inputs(values, birth, place) + name.value + listOf(interests.value)
    private var savedEdits by mutableStateOf(edits)
    val unsaved get() = edits != savedEdits

    /** Refresh persisted fields only while neither newer input nor a save owns this editor. */
    fun afterPublication(result: ProfilePublished, lang: String, saving: Boolean = false): ProfileEditor =
        if (unsaved || saving) this else ProfileEditor(result.currentDraft.draft(), lang)

    suspend fun save(persist: (ProfileDraft) -> Unit): Int {
        val submitted = edits
        val submittedInterests = interests.value
        val tags = submittedInterests.takeUnless { it == savedInterestInput }
        val draft = ProfileDraft(values.toMap(), name = name.value, interests = tags)
        val result = saveEdits(draft, birth, place, persist)
        if (result.status == R.string.profile_saved) {
            // Even a late success changes what a subsequent explicit undo must replace.
            savedInterestInput = submittedInterests
            if (edits == submitted) {
                birth.seeking.showSaved(checkNotNull(result.seeking))
                savedEdits = edits
            } else {
                // An older save must neither normalize newer inputs nor mark them saved.
                savedEdits = submitted
            }
        }
        return result.status
    }
}

private fun inputs(values: Map<String, Int>, birth: BirthInputs, place: PlaceInputs) =
    listOf(
        values.toMap(), birth.year, birth.month, birth.day, birth.height, birth.about, place.country, place.place,
        place.text, birth.seeking.tracked
    )
