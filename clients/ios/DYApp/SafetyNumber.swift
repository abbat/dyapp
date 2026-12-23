import CoreImage
import SwiftUI
#if os(iOS)
    import AVFoundation
    import UIKit
    import UniformTypeIdentifiers
    import Vision
    import VisionKit
#endif

/// The QR code of `payload`, six pixels to a module so a camera can read it from a screen.
func safetyQRImage(_ payload: Data) -> CGImage? {
    guard let matrix = safetyQrMatrix(payload: payload) else { return nil }
    let size = Int(matrix.size)
    let side = (size + 8) * 6
    var pixels = Data(repeating: 255, count: side * side)
    for (index, dark) in matrix.modules.enumerated() where dark {
        let start = (24 + index / size * 6) * side + 24 + index % size * 6
        for row in 0..<6 {
            let offset = start + row * side
            pixels.replaceSubrange(offset..<(offset + 6), with: repeatElement(UInt8(0), count: 6))
        }
    }
    guard let provider = CGDataProvider(data: pixels as CFData) else { return nil }
    return CGImage(
        width: side, height: side, bitsPerComponent: 8, bitsPerPixel: 8,
        bytesPerRow: side, space: CGColorSpaceCreateDeviceGray(), bitmapInfo: [],
        provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
}

/// What the two people compare out of band.
struct SafetyNumberSheet: View {
    @Environment(\.dismiss) private var dismiss
    #if os(iOS)
        @State private var confirmingCopy = false
        @State private var pickingQR = false
        @State private var scanningQR = false
        @State private var cameraUnavailable = false
        @State private var scanResult: Bool?
        @State private var scanOpening = UUID()
    #endif
    let me: String?
    let peer: String
    let isCurrent: () -> Bool

    var body: some View {
        #if os(iOS)
            VStack(spacing: 0) {
                ScrollView { comparison.padding() }
                Divider()
                done.padding()
            }
        #else
            VStack(alignment: .leading, spacing: DesignSpacing.regular) {
                comparison
                done
            }
            .padding()
            .frame(minWidth: 320)
        #endif
    }

    private var done: some View {
        HStack {
            Spacer()
            Button("safety.done") { dismiss() }.accessibilityIdentifier("safety-done")
        }
    }

    private var comparison: some View {
        VStack(alignment: .leading, spacing: DesignSpacing.regular) {
            Text("safety.action").font(.headline)
                .fixedSize(horizontal: false, vertical: true)
            if let me, let number = safetyNumberText(mine: me, theirs: peer) {
                Text(verbatim: number)
                    .font(.system(.body, design: .monospaced))
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("safety-number")
                    .modifier(ProfileTextSizeEvidence())
                if let payload = safetyQrPayload(mine: me, theirs: peer),
                    let code = safetyQRImage(payload)
                {
                    Image(code, scale: 1, label: Text("safety.qr"))
                        .interpolation(.none)
                        .accessibilityIdentifier("safety-qr")
                }
                Text("safety.compare").font(.caption)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("safety-comparison-guidance")
                    .modifier(ProfileTextSizeEvidence())
                #if os(iOS)
                    if #available(iOS 17.0, *) {
                        scanControls(mine: me)
                    }
                    Button {
                        confirmingCopy = true
                    } label: {
                        Text("safety.copy").fixedSize(horizontal: false, vertical: true)
                    }
                    .accessibilityIdentifier("safety-copy")
                    .confirmationDialog("safety.copy", isPresented: $confirmingCopy) {
                        Button("safety.copy") {
                            guard isCurrent() else { return }
                            UIPasteboard.general.setItems(
                                [[UTType.plainText.identifier: number]],
                                options: safetyCopyOptions(now: Date()))
                        }
                        .accessibilityIdentifier("safety-copy-confirm")
                        Button("search.cancel", role: .cancel) {}
                    } message: {
                        Text("safety.copy.warning")
                    }
                #endif
            } else {
                Text("safety.failed").font(.caption).accessibilityIdentifier("safety-error")
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    #if os(iOS)
        private var deniesCameraForUITest: Bool {
            #if DEBUG
                ProcessInfo.processInfo.arguments.contains("--ui-test-camera-denied")
            #else
                false
            #endif
        }

        @available(iOS 17.0, *)
        @ViewBuilder
        private func cameraControls(mine: String) -> some View {
            if DataScannerViewController.isSupported || deniesCameraForUITest {
                Button("devices.code.camera") { requestCamera() }
                    .accessibilityIdentifier("safety-camera")
                    .sheet(isPresented: $scanningQR) {
                        let opening = scanOpening
                        LinkCameraScanner { barcode in
                            guard scanningQR, scanOpening == opening, isCurrent() else {
                                return true
                            }
                            let expected = safetyQrPayload(mine: peer, theirs: mine)
                            scanResult =
                                expected.map { barcode.observation.payloadData == $0 } ?? false
                            scanningQR = false
                            return true
                        } unavailable: {
                            guard scanningQR, scanOpening == opening, isCurrent() else { return }
                            scanningQR = false
                            cameraUnavailable = true
                        }
                    }
            }
        }

        private func requestCamera() {
            let opening = UUID()
            scanOpening = opening
            scanResult = nil
            cameraUnavailable = false
            Task {
                let granted =
                    deniesCameraForUITest ? false : await AVCaptureDevice.requestAccess(for: .video)
                guard scanOpening == opening, isCurrent() else { return }
                scanningQR = granted
                cameraUnavailable = !granted
            }
        }

        @available(iOS 17.0, *)
        @ViewBuilder
        private func scanControls(mine: String) -> some View {
            cameraControls(mine: mine)
            if cameraUnavailable {
                Text("safety.camera.unavailable")
                    .accessibilityIdentifier("safety-camera-error")
            }
            Button {
                scanOpening = UUID()
                scanResult = nil
                pickingQR = true
            } label: {
                Text("safety.scan").fixedSize(horizontal: false, vertical: true)
            }
            .accessibilityIdentifier("safety-scan")
            .sheet(isPresented: $pickingQR) {
                let opening = scanOpening
                PhotoPicker { data in
                    guard pickingQR, scanOpening == opening, isCurrent() else { return }
                    pickingQR = false
                    guard let data, let expected = safetyQrPayload(mine: peer, theirs: mine) else {
                        return
                    }
                    Task {
                        let matched = await IdentityIO.performBlocking {
                            safetyQRMatches(data, expected: expected)
                        }
                        guard scanOpening == opening, isCurrent() else { return }
                        scanResult = matched
                    }
                }
            }
            if let scanResult {
                Text(LocalizedStringKey(scanResult ? "safety.scan.match" : "safety.scan.failed"))
                    .accessibilityIdentifier("safety-scan-result")
            }
        }
    #endif
}

#if os(iOS)
    func safetyCopyOptions(now: Date) -> [UIPasteboard.OptionsKey: Any] {
        [.localOnly: true, .expirationDate: now.addingTimeInterval(60)]
    }

    @available(iOS 17.0, *)
    nonisolated func safetyQRMatches(_ data: Data, expected: Data) -> Bool {
        guard let image = try? PhotoPrep.decoded(data, purpose: .chat) else { return false }
        guard let observed = try? safetyQRObservations(in: image) else { return false }
        return observed.count == 1
            && observed.first.flatMap { safetyQRDecodedPayload($0) } == expected
    }

    @available(iOS 17.0, *)
    nonisolated func safetyQRDecodedPayload(_ observation: VNBarcodeObservation) -> Data? {
        guard let descriptor = observation.barcodeDescriptor as? CIQRCodeDescriptor else {
            return observation.payloadData
        }
        return decodeSafetyQRByteStream(
            descriptor.errorCorrectedPayload, symbolVersion: descriptor.symbolVersion)
    }

    func decodeSafetyQRByteStream(_ data: Data, symbolVersion: Int) -> Data? {
        guard (1...40).contains(symbolVersion) else { return nil }
        var stream = SafetyQRBitStream(data: data)
        let countBits = symbolVersion > 9 ? 16 : 8
        guard stream.readBits(4) == 0x4,
            let count = stream.readBits(countBits), count > 0,
            let decoded = stream.readBytes(count),
            stream.readBits(4) == 0
        else { return nil }
        return decoded
    }

    private struct SafetyQRBitStream {
        let data: Data
        var bitOffset = 0

        var bitsRemaining: Int { data.count * 8 - bitOffset }

        mutating func readBits(_ count: Int) -> Int? {
            guard count > 0, bitsRemaining >= count else { return nil }
            var value = 0
            for _ in 0..<count {
                let index = data.index(data.startIndex, offsetBy: bitOffset / 8)
                let bit = (data[index] >> (7 - bitOffset % 8)) & 1
                value = (value << 1) | Int(bit)
                bitOffset += 1
            }
            return value
        }

        mutating func readBytes(_ count: Int) -> Data? {
            guard count <= bitsRemaining / 8 else { return nil }
            var decoded = Data()
            decoded.reserveCapacity(count)
            for _ in 0..<count {
                guard let byte = readBits(8) else { return nil }
                decoded.append(UInt8(byte))
            }
            return decoded
        }
    }

    @available(iOS 17.0, *)
    nonisolated func safetyQRObservations(in image: CGImage) throws -> [VNBarcodeObservation] {
        let request = VNDetectBarcodesRequest()
        request.symbologies = [.qr]
        #if targetEnvironment(simulator)
            // Use the simulator's supported CPU implementation for each barcode compute stage.
            if let stages = try? request.supportedComputeStageDevices {
                for (stage, devices) in stages {
                    for case .cpu(let device) in devices {
                        request.setComputeDevice(.cpu(device), for: stage)
                        break
                    }
                }
            }
        #endif
        let handler = VNImageRequestHandler(ciImage: CIImage(cgImage: image), options: [:])
        if (try? handler.perform([request])) != nil,
            let results = request.results, !results.isEmpty
        {
            return results
        }
        // Older Vision revisions use a different barcode detector.
        let fallback = VNDetectBarcodesRequest()
        fallback.revision = VNDetectBarcodesRequestRevision1
        fallback.symbologies = [.qr]
        try handler.perform([fallback])
        return fallback.results ?? []
    }
#endif
