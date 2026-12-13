package com.dyapp

/** Identifies the reference state in clients/android/prototype/index.html. */
@Target(AnnotationTarget.FUNCTION)
@Retention(AnnotationRetention.SOURCE)
internal annotation class PrototypeKey(val value: String)
