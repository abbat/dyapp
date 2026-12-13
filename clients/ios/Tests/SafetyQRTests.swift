import CoreImage.CIFilterBuiltins
@testable import DYApp
import UIKit
import Vision
import XCTest

final class SafetyQRTests: XCTestCase {
    func testSafetyQRRendererPreservesModulesAndQuietZone() throws {
        let payload = try XCTUnwrap(
            safetyQrPayload(
                mine: String(repeating: "00", count: 32),
                theirs: String(repeating: "ff", count: 32)))
        let matrix = try XCTUnwrap(safetyQrMatrix(payload: payload))
        let image = try XCTUnwrap(safetyQRImage(payload))
        let data = try XCTUnwrap(image.dataProvider?.data)
        let pixels = try XCTUnwrap(CFDataGetBytePtr(data))
        let modules = Int(matrix.size)
        let side = (modules + 8) * 6
        XCTAssertEqual(image.width, side)
        XCTAssertEqual(image.height, side)
        XCTAssertEqual(image.bytesPerRow, side)
        guard CFDataGetLength(data) == side * side else {
            XCTFail("Unexpected QR pixel buffer size")
            return
        }
        for pixelY in 0..<side {
            for pixelX in 0..<side {
                let row = pixelY / 6 - 4
                let column = pixelX / 6 - 4
                let inside = (0..<modules).contains(row) && (0..<modules).contains(column)
                let dark = inside && matrix.modules[row * modules + column]
                guard pixels[pixelY * side + pixelX] == (dark ? 0 : 255) else {
                    XCTFail("Unexpected QR pixel at (\(pixelX), \(pixelY))")
                    return
                }
            }
        }
    }

    func testSafetyQRByteStreamDecodesOnlyOneCompleteByteSegment() throws {
        XCTAssertEqual(
            decodeSafetyQRByteStream(Data([0x40, 0x14, 0x10]), symbolVersion: 1),
            Data("A".utf8))
        let payload = try XCTUnwrap(
            safetyQrPayload(
                mine: String(repeating: "00", count: 32),
                theirs: String(repeating: "11", count: 32)))
        for version in [5, 10] {
            let stream = qrByteStream(payload, version: version)
            XCTAssertEqual(decodeSafetyQRByteStream(stream, symbolVersion: version), payload)
        }
        XCTAssertNil(
            decodeSafetyQRByteStream(qrByteStream(payload, version: 5, mode: 1), symbolVersion: 5))
        XCTAssertNil(
            decodeSafetyQRByteStream(
                qrByteStream(payload, version: 5, secondSegment: true), symbolVersion: 5))
        let truncated = Data(qrByteStream(payload, version: 5, padding: false).dropLast())
        XCTAssertNil(decodeSafetyQRByteStream(truncated, symbolVersion: 5))
    }

    func testCopyIsLocalAndExpiresAfterOneMinute() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let options = safetyCopyOptions(now: now)
        XCTAssertEqual(options[.localOnly] as? Bool, true)
        XCTAssertEqual(
            options[.expirationDate] as? Date, now.addingTimeInterval(60))
    }

    func testScanRequiresTheCurrentContactInTheCorrectOrder() throws {
        guard #available(iOS 17.0, *) else {
            throw XCTSkip("Vision binary QR payloads unavailable")
        }
        let mine = String(repeating: "00", count: 32)
        let contact = String(repeating: "11", count: 32)
        let expected = try XCTUnwrap(safetyQrPayload(mine: contact, theirs: mine))
        let reversed = try XCTUnwrap(safetyQrPayload(mine: mine, theirs: contact))
        let image = try XCTUnwrap(safetyQRImage(expected))
        let png = try photo(expected)
        XCTAssertTrue(
            safetyQRMatches(png, expected: expected),
            scanDiagnostics(image, png: png, expected: expected))
        XCTAssertFalse(safetyQRMatches(try photo(reversed), expected: expected))
        XCTAssertFalse(safetyQRMatches(try photo(expected, copies: 2), expected: expected))
        XCTAssertFalse(safetyQRMatches(Data("invalid image".utf8), expected: expected))
    }

    @available(iOS 17.0, *)
    private func scanDiagnostics(_ generated: CGImage, png: Data, expected: Data) -> String {
        let direct = barcodeDiagnostics(generated, expected: expected)
        let control = Data(repeating: 65, count: expected.count)
        let ascii = safetyQRImage(control).map { barcodeDiagnostics($0, expected: control) }
        func systemControl(_ payload: Data) -> String {
            let filter = CIFilter.qrCodeGenerator()
            filter.message = payload
            let image = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 8, y: 8))
            return image.flatMap { CIContext().createCGImage($0, from: $0.extent) }
                .map { barcodeDiagnostics($0, expected: payload) } ?? "no image"
        }
        do {
            let prepared = try PhotoPrep.decoded(png, purpose: .chat)
            let decoded = barcodeDiagnostics(prepared, expected: expected)
            return "Generated: \(direct), prepared PNG: \(decoded), "
                + "ASCII: \(ascii ?? "no image"), Core Image ASCII: \(systemControl(control)), "
                + "Core Image binary: \(systemControl(expected))"
        } catch {
            return "Generated: \(direct); PNG preparation failed: \(error)"
        }
    }

    @available(iOS 17.0, *)
    private func barcodeDiagnostics(_ image: CGImage, expected: Data) -> String {
        do {
            let results = try safetyQRObservations(in: image)
            let payloads = results.map { result in
                let raw =
                    result.payloadData.map {
                        $0.isEmpty ? "payloadData=empty" : "payloadData=\($0.count)"
                    } ?? "payloadData=nil"
                guard let descriptor = result.barcodeDescriptor as? CIQRCodeDescriptor else {
                    return "\(raw), descriptor=none, matches=\(result.payloadData == expected)"
                }
                let decoded = safetyQRDecodedPayload(result)
                return "\(raw), descriptor=QR, version=\(descriptor.symbolVersion), "
                    + "streamBytes=\(descriptor.errorCorrectedPayload.count), "
                    + "decodedBytes=\(decoded?.count ?? 0), matches=\(decoded == expected)"
            }
            let dimensions = "\(image.width)x\(image.height)"
            return "\(dimensions), expectedBytes=\(expected.count), observations=\(payloads)"
        } catch {
            return "Vision failed: \(error)"
        }
    }

    private func qrByteStream(
        _ payload: Data, version: Int, mode: Int = 4, secondSegment: Bool = false,
        padding: Bool = true
    ) -> Data {
        var bits: [UInt8] = []
        func append(_ value: Int, count: Int) {
            for shift in stride(from: count - 1, through: 0, by: -1) {
                bits.append(UInt8((value >> shift) & 1))
            }
        }
        let countBits = version > 9 ? 16 : 8
        append(mode, count: 4)
        append(payload.count, count: countBits)
        for byte in payload { append(Int(byte), count: 8) }
        if secondSegment {
            append(4, count: 4)
            append(1, count: countBits)
            append(0xab, count: 8)
        }
        append(0, count: 4)
        while bits.count % 8 != 0 { bits.append(0) }
        var stream = stride(from: 0, to: bits.count, by: 8).map { start in
            bits[start..<start + 8].reduce(UInt8(0)) { ($0 << 1) | $1 }
        }
        if padding { stream.append(contentsOf: [0xec, 0x11]) }
        return Data(stream)
    }

    private func photo(_ payload: Data, copies: Int = 1) throws -> Data {
        let image = try XCTUnwrap(safetyQRImage(payload))
        let stride = image.width + 48
        let size = CGSize(width: stride * copies, height: image.height + 48)
        let renderer = UIGraphicsImageRenderer(size: size)
        return try XCTUnwrap(
            renderer.image { context in
                UIColor.white.setFill()
                context.fill(CGRect(origin: .zero, size: size))
                for index in 0..<copies {
                    UIImage(cgImage: image).draw(at: CGPoint(x: 24 + stride * index, y: 24))
                }
            }.pngData())
    }
}
