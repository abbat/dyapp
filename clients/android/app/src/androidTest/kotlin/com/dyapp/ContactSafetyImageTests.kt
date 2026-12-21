package com.dyapp

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.net.Uri
import androidx.core.graphics.createBitmap
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.dyapp.MobileQrMatrix
import uniffi.dyapp.SafetyQrScan
import uniffi.dyapp.safetyQrMatrix
import uniffi.dyapp.safetyQrPayload
import java.io.File
import java.io.OutputStream

private const val PIXELS_PER_MODULE = 6
private const val QUIET_MODULES = 4

/** Checks the same selected-image decoder and JNI classifier used on the safety screen. */
class ContactSafetyImageTests {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val owner = "11".repeat(32)
    private val peer = "22".repeat(32)
    private val other = "33".repeat(32)

    @Test
    fun selectedImageMatchesTheReversePair() {
        assertEquals(SafetyQrScan.MATCHED, scan(matrix(owner)))
    }

    @Test
    fun selectedImageForAnotherPairIsForeign() {
        assertEquals(SafetyQrScan.FOREIGN, scan(matrix(other)))
    }

    @Test
    fun selectedImageWithInvalidPayloadIsRejected() {
        val payload = checkNotNull(safetyQrPayload(peer, owner)).apply { this[0] = 0x7f }
        assertEquals(SafetyQrScan.INVALID, scan(checkNotNull(safetyQrMatrix(payload))))
    }

    @Test
    fun selectedImageContainingTwoCodesIsAmbiguous() {
        assertEquals(SafetyQrScan.MULTIPLE, scan(matrix(owner), matrix(other)))
    }

    private fun matrix(destination: String): MobileQrMatrix =
        checkNotNull(safetyQrMatrix(checkNotNull(safetyQrPayload(peer, destination))))

    private fun scan(vararg matrices: MobileQrMatrix): SafetyQrScan {
        val file = File.createTempFile("contact-safety-", ".png", context.cacheDir)
        try {
            file.outputStream().use { writeSafetyQrPng(it, *matrices) }
            return contactSafetyScan(context, Uri.fromFile(file), owner, peer)
        } finally {
            file.delete()
        }
    }
}

internal fun writeSafetyQrPng(output: OutputStream, vararg matrices: MobileQrMatrix) {
    val side = (matrices.maxOf { it.size } + 2 * QUIET_MODULES) * PIXELS_PER_MODULE
    val image = createBitmap(side * matrices.size, side, Bitmap.Config.ARGB_8888)
    try {
        image.eraseColor(Color.WHITE)
        val canvas = Canvas(image)
        matrices.forEachIndexed { index, matrix -> drawCode(canvas, matrix, index * side) }
        check(image.compress(Bitmap.CompressFormat.PNG, 100, output))
    } finally {
        image.recycle()
    }
}

private fun drawCode(canvas: Canvas, matrix: MobileQrMatrix, offset: Int) {
    val paint = Paint().apply { color = Color.BLACK }
    matrix.modules.forEachIndexed { index, dark ->
        if (dark) {
            val x = offset + (index % matrix.size + QUIET_MODULES) * PIXELS_PER_MODULE
            val y = (index / matrix.size + QUIET_MODULES) * PIXELS_PER_MODULE
            canvas.drawRect(
                x.toFloat(),
                y.toFloat(),
                (x + PIXELS_PER_MODULE).toFloat(),
                (y + PIXELS_PER_MODULE).toFloat(),
                paint,
            )
        }
    }
}
