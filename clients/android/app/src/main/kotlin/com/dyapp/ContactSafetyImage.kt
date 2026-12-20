package com.dyapp

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.ImageDecoder
import android.net.Uri
import uniffi.dyapp.SafetyQrFrameSize
import uniffi.dyapp.SafetyQrScan
import uniffi.dyapp.safetyQrFrameSize
import uniffi.dyapp.scanSafetyQr
import java.nio.ByteBuffer

private const val PICKED_QR_MAX_BYTES = 2_097_152uL
private const val PICKED_QR_MAX_PIXELS = 16_000_000L
private const val RED_WEIGHT = 299
private const val GREEN_WEIGHT = 587
private const val BLUE_WEIGHT = 114
private const val LUMA_SCALE = 1000
private const val WHITE = 255

/** The picker supplies one bounded PNG/JPEG. Core owns the raster dimensions and matching. */
internal fun contactSafetyScan(context: Context, uri: Uri, owner: String, peer: String): SafetyQrScan {
    val bytes = checkNotNull(context.contentResolver.openInputStream(uri)).use { input ->
        readPickedBytes(input, PICKED_QR_MAX_BYTES)
    }
    var target: SafetyQrFrameSize? = null
    val bitmap = ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, header, _ ->
        require(header.mimeType == "image/png" || header.mimeType == "image/jpeg")
        val width = header.size.width
        val height = header.size.height
        require(width > 0 && height > 0 && width.toLong() * height <= PICKED_QR_MAX_PIXELS)
        val dimensions = checkNotNull(safetyQrFrameSize(width.toUInt(), height.toUInt()))
        target = dimensions
        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        decoder.setTargetSize(dimensions.width.toInt(), dimensions.height.toInt())
    }
    return try {
        val width = bitmap.width.toUInt()
        val height = bitmap.height.toUInt()
        val dimensions = checkNotNull(target)
        require(width == dimensions.width && height == dimensions.height)
        scanSafetyQr(width, height, bitmap.grayscale(), owner, peer)
    } finally {
        bitmap.recycle()
    }
}

private fun Bitmap.grayscale(): ByteArray {
    val result = ByteArray(width * height)
    val row = IntArray(width)
    repeat(height) { y ->
        getPixels(row, 0, width, 0, y, width, 1)
        row.forEachIndexed { x, color ->
            val weight = Color.red(color) * RED_WEIGHT + Color.green(color) * GREEN_WEIGHT +
                Color.blue(color) * BLUE_WEIGHT
            val alpha = Color.alpha(color)
            result[y * width + x] = ((weight / LUMA_SCALE * alpha + WHITE * (WHITE - alpha)) / WHITE).toByte()
        }
    }
    return result
}
