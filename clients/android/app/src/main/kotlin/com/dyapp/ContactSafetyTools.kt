package com.dyapp

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.dyapp.SafetyQrScan

@Composable
internal fun ContactSafetyTools(owner: String, peer: String, code: ContactSafetyCode) {
    SafetyImagePicker(owner, peer)
    SafetyCopyButton(code.number)
}

@Composable
private fun SafetyImagePicker(owner: String, peer: String) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var result by remember(owner, peer) { mutableStateOf<Int?>(null) }
    var selecting by remember(owner, peer) { mutableStateOf(false) }
    val picker = rememberLauncherForActivityResult(PickVisualMedia()) { uri ->
        selecting = uri != null
        if (uri != null) {
            result = R.string.safety_scanning
            scope.launch {
                val status = withContext(Dispatchers.IO) {
                    runCatching { contactSafetyScan(context, uri, owner, peer) }.getOrNull()
                }
                result = safetyScanLabel(status)
                selecting = false
            }
        }
    }
    TextButton(
        onClick = {
            selecting = true
            result = null
            picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
        },
        enabled = !selecting,
        modifier = Modifier.testTag("safety-scan"),
    ) { Text(stringResource(R.string.safety_scan)) }
    result?.let { Text(stringResource(it), Modifier.testTag("safety-scan-result")) }
}

private fun safetyScanLabel(result: SafetyQrScan?): Int = when (result) {
    SafetyQrScan.MATCHED -> R.string.safety_match
    SafetyQrScan.FOREIGN -> R.string.safety_foreign
    else -> R.string.safety_invalid
}
