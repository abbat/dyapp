package com.dyapp

import uniffi.dyapp.GroupRole
import uniffi.dyapp.GroupState

internal fun memberRole(role: GroupRole) = when (role) {
    GroupRole.OWNER -> R.string.groups_role_owner
    GroupRole.ADMIN -> R.string.groups_role_admin
    GroupRole.MEMBER -> R.string.groups_role_member
}

internal fun memberState(state: GroupState) = when (state) {
    GroupState.INVITED -> R.string.groups_state_invited
    GroupState.MEMBER -> R.string.groups_state_member
    GroupState.LEFT -> R.string.groups_state_left
    GroupState.REMOVED -> R.string.groups_state_removed
    GroupState.AWAITING_APPROVAL -> R.string.groups_state_awaiting_approval
    GroupState.BANNED -> R.string.groups_state_banned
}
