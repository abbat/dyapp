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
        let filter = CIFilter.qrCodeGenerator()
        filter.message = control
        let image = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 8, y: 8))
        let system =
            image.flatMap { CIContext().createCGImage($0, from: $0.extent) }
            .map { barcodeDiagnostics($0, expected: control) } ?? "no image"
        do {
            let prepared = try PhotoPrep.decoded(png, purpose: .chat)
            let decoded = barcodeDiagnostics(prepared, expected: expected)
            return "Generated: \(direct), prepared PNG: \(decoded), "
                + "ASCII: \(ascii ?? "no image"), Core Image control: \(system)"
        } catch {
            return "Generated: \(direct); PNG preparation failed: \(error)"
        }
    }

    @available(iOS 17.0, *)
    private func barcodeDiagnostics(_ image: CGImage, expected: Data) -> String {
        let request = VNDetectBarcodesRequest()
        request.symbologies = [.qr]
        do {
            try VNImageRequestHandler(cgImage: image, options: [:]).perform([request])
            let results = request.results ?? []
            let payloads = results.map { result in
                "bytes=\(result.payloadData?.count ?? 0), matches=\(result.payloadData == expected)"
            }
            let dimensions = "\(image.width)x\(image.height)"
            return "\(dimensions), expectedBytes=\(expected.count), observations=\(payloads)"
        } catch {
            return "Vision failed: \(error)"
        }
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
