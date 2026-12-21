package com.dyapp

import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.SocketException
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread

/** Localhost is the only host Android 12 accepts for a NetworkMonitor test URL. */
internal class MailValidationEndpoint : AutoCloseable {
    private val listener = ServerSocket(0, 4, InetAddress.getByName("127.0.0.1"))
    private val replies = LinkedBlockingQueue<Int>()
    private val accepting = AtomicBoolean()
    private val failure = AtomicReference<Throwable?>()
    private val worker = thread(name = "mail-validation", isDaemon = true) {
        try {
            while (!listener.isClosed) listener.accept().use(::serve)
        } catch (error: SocketException) {
            if (!listener.isClosed) failure.set(error)
        } catch (error: Exception) {
            failure.set(error)
        }
    }

    val url: String get() = "http://localhost:${listener.localPort}/mail-validation"

    fun acceptProbes() {
        accepting.set(true)
    }

    fun awaitReplies(expected: Int, count: Int) {
        val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(60)
        repeat(count) {
            var reply: Int?
            do {
                reply = replies.poll(deadline - System.nanoTime(), TimeUnit.NANOSECONDS)
                check(reply != null) { "No HTTP $expected reply from the validation fixture: ${failure.get()}" }
            } while (reply != expected)
        }
    }

    private fun serve(socket: Socket) {
        socket.soTimeout = 5_000
        val request = socket.getInputStream().bufferedReader(Charsets.US_ASCII).readLine()
        val status = when {
            request?.startsWith("GET /mail-validation HTTP/") != true -> 404
            accepting.get() -> 204
            else -> 503
        }
        val reason = when (status) {
            204 -> "No Content"
            503 -> "Service Unavailable"
            else -> "Not Found"
        }
        val headers = "HTTP/1.1 $status $reason\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        socket.getOutputStream().write(headers.toByteArray(Charsets.US_ASCII))
        replies.offer(status)
    }

    override fun close() {
        listener.close()
        worker.join(6_000)
        check(!worker.isAlive) { "Validation fixture did not stop" }
    }
}
