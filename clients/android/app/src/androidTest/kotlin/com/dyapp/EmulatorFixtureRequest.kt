package com.dyapp

import java.net.InetSocketAddress
import java.net.Socket

internal fun postToEmulatorFixture(port: Int, path: String, action: String, timeoutMs: Int = 30_000) {
    Socket().use { socket ->
        socket.connect(InetSocketAddress("10.0.2.2", port), 10_000)
        socket.soTimeout = timeoutMs
        val request = "POST /$path HTTP/1.0\r\nHost: 10.0.2.2\r\nContent-Length: 0\r\n\r\n"
        socket.getOutputStream().write(request.toByteArray(Charsets.US_ASCII))
        val response = socket.getInputStream().bufferedReader(Charsets.US_ASCII).readLine()
        check(response?.split(' ')?.getOrNull(1) == "204") { "$action failed: $response" }
    }
}
