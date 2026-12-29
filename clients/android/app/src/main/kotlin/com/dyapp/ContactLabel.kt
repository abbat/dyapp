package com.dyapp

import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.TextStyle
import uniffi.dyapp.ContactNameView

private const val CONTACT_LABEL_SEPARATOR = " \u00B7 "

@Composable
internal fun ContactLabel(
    peer: String,
    view: ContactNameView?,
    modifier: Modifier = Modifier,
    style: TextStyle = LocalTextStyle.current,
) {
    val name = view?.name.orEmpty()
    val verified = view?.verified
    if (name.isEmpty() || verified == null) {
        Text(if (name.isEmpty()) shortPeerId(peer) else name, modifier, style = style)
        return
    }
    val short = shortPeerId(peer)
    val meaning = stringResource(if (verified) R.string.safety_verified else R.string.safety_unverified)
    val accessibility = Modifier.clearAndSetSemantics {
        contentDescription = "$name$CONTACT_LABEL_SEPARATOR$meaning$CONTACT_LABEL_SEPARATOR$short"
    }
    val publicName = "$name$CONTACT_LABEL_SEPARATOR"
    val shortLabel = "$CONTACT_LABEL_SEPARATOR$short"
    Row(accessibility.then(modifier), verticalAlignment = Alignment.CenterVertically) {
        Text(publicName, Modifier.weight(1f, fill = false), style = style)
        Icon(
            painterResource(if (verified) R.drawable.ic_shield_check else R.drawable.ic_shield_question),
            contentDescription = null,
            tint = LocalContentColor.current,
        )
        Text(shortLabel, style = style)
    }
}
