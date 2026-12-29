package com.dyapp

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import uniffi.dyapp.SearchEmployerMode
import uniffi.dyapp.searchEmployerFilter
import uniffi.dyapp.searchExcludedEmployers
import uniffi.dyapp.searchPastedEmployerNames

/** The employer choices with their test tags and labels. */
internal enum class EmployerKind(val tag: String, val label: Int, val mode: SearchEmployerMode) {
    ANY("search-employer-any", R.string.search_employer_any, SearchEmployerMode.ANY),
    SAME("search-employer-same", R.string.search_employer_same, SearchEmployerMode.SAME),
    EXCLUDE("search-employer-exclude", R.string.search_employer_exclude, SearchEmployerMode.EXCLUDE),
}

/** The employer filter: it narrows verified results on this device, so it is shown whatever the nodes offer. */
internal class EmployerFilter {
    var kind by mutableStateOf(EmployerKind.ANY)
    var company by mutableStateOf("")
    var excluded by mutableStateOf(emptyList<String>())
    var entry by mutableStateOf("")

    fun submit(legacy: Boolean) {
        excluded = excluded + searchPastedEmployerNames(entry, legacy)
        entry = ""
    }

    /** The shared core interprets raw text; the platform owns only fields and labels. */
    fun employer() = if (kind == EmployerKind.EXCLUDE) {
        searchExcludedEmployers(excluded)
    } else {
        searchEmployerFilter(kind.mode, company)
    }
}

@Composable
internal fun EmployerFilterFields(filter: EmployerFilter) {
    Column(Modifier.selectableGroup()) {
        Text(stringResource(R.string.search_employer))
        EmployerKind.entries.forEach { ChoiceRow(it.tag, it.label, filter.kind == it) { filter.kind = it } }
    }
    if (filter.kind == EmployerKind.EXCLUDE) {
        ExcludedCompanyFields(filter)
    } else if (filter.kind == EmployerKind.SAME) {
        OutlinedTextField(
            filter.company,
            { filter.company = it },
            Modifier.fillMaxWidth().testTag("search-company"),
            label = { Text(stringResource(R.string.search_company)) },
            singleLine = true
        )
    }
    Caption(stringResource(R.string.search_employer_notice), Modifier.testTag("search-employer-notice"))
}

@Composable
private fun ExcludedCompanyFields(filter: EmployerFilter) {
    val focus = remember { FocusRequester() }
    ExcludedCompanyTags(filter, focus)
    OutlinedTextField(
        filter.entry,
        { filter.entry = it },
        Modifier.fillMaxWidth().focusRequester(focus).testTag("search-company-entry"),
        label = { Text(stringResource(R.string.search_company)) },
        maxLines = 4
    )
    TextButton(
        onClick = { filter.submit(false) },
        enabled = filter.entry.isNotBlank(),
        modifier = Modifier.testTag("search-company-add")
    ) { Text(stringResource(R.string.search_company_add)) }
    TextButton(
        onClick = { filter.submit(true) },
        enabled = filter.entry.isNotBlank(),
        modifier = Modifier.testTag("search-company-import")
    ) { Text(stringResource(R.string.search_company_import)) }
}

@Composable
private fun ExcludedCompanyTags(filter: EmployerFilter, focus: FocusRequester) {
    DismissibleTags(
        filter.excluded,
        DismissibleTagStyle(
            itemTag = { "search-company-item-$it" },
            removeTag = { "search-company-remove-$it" },
            label = { stringResource(R.string.search_company_remove, it) },
        ),
        onRemove = { index ->
            filter.excluded = filter.excluded.filterIndexed { position, _ -> position != index }
            focus.requestFocus()
        },
    )
}
