package com.dyapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.dyapp.androidContextReady
import uniffi.dyapp.androidDnsProbe

class NativeDnsTests {
    @Test
    fun applicationStartupResolvesControlledHostnameAndDialsLiteralAddress() {
        assertTrue(androidContextReady())
        assertEquals(
            LITERAL_RESULT,
            androidDnsProbe(
                nameServer = "10.0.2.2:53535",
                hostname = "dyapp.test.",
                expected = "10.0.2.2",
                literal = "10.0.2.2:33445",
            ),
        )
    }

    @Test
    fun unavailableResolverConfigurationStillAllowsLiteralAddressUse() {
        assertTrue(androidContextReady())
        assertEquals(
            LITERAL_RESULT,
            androidDnsProbe(
                nameServer = null,
                hostname = "dyapp.test.",
                expected = "10.0.2.2",
                literal = "10.0.2.2:33445",
            ),
        )
    }

    private companion object {
        const val LITERAL_RESULT = "literal=10.0.2.2:33445"
    }
}
