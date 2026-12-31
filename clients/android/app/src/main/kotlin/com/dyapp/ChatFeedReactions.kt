package com.dyapp

/** Reaction submissions retain the feed's identity lease and refresh its rows. */
internal fun ChatFeed.react(
    target: ReactionTarget,
    emoji: String,
    removed: Boolean,
) = runCatching {
    RustBridge.withChats(opened) {
        it.submitReaction(target.groupId, target.author, target.id, emoji, removed)
    }
}.also { read() }
