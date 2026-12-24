// The camera looking for the drawing of "Entrar em outro aparelho". The pictures are read on the device and
// thrown away.
import AVFoundation
import AnarchyShared
import SwiftUI
import UIKit

struct Scan: View {
    @Environment(\.words) private var words
    /// What was read, or nothing when the person would rather type.
    let done: (String?) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text(words.app_scanText).letters()
            Viewfinder { done($0) }
            PillButton(text: words.app_typeInstead, wide: true) { done(nil) }
        }
        .padding(20)
    }
}

/// The camera, off the screen's own thread: it takes a moment to start.
private final class Camera: @unchecked Sendable {
    let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "scan")

    func start() {
        queue.async { [self] in session.startRunning() }
    }

    func stop() {
        queue.async { [self] in session.stopRunning() }
    }
}

private struct Viewfinder: UIViewRepresentable {
    let read: (String) -> Void

    final class Preview: UIView {
        override static var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
    }

    @MainActor
    final class Coordinator: NSObject, AVCaptureMetadataOutputObjectsDelegate {
        fileprivate let camera = Camera()
        private let read: (String) -> Void
        private var done = false

        init(_ read: @escaping (String) -> Void) {
            self.read = read
        }

        nonisolated func metadataOutput(
            _: AVCaptureMetadataOutput, didOutput found: [AVMetadataObject], from _: AVCaptureConnection
        ) {
            let text = (found.first as? AVMetadataMachineReadableCodeObject)?.stringValue
            // Given on the main queue, as asked.
            MainActor.assumeIsolated {
                // The drawing of another thing is not followed anywhere.
                if !done, let text, isPairing(text) {
                    done = true
                    read(text)
                }
            }
        }
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(read)
    }

    func makeUIView(context: Context) -> Preview {
        let view = Preview()
        let camera = context.coordinator.camera
        if let device = AVCaptureDevice.default(for: .video), let input = try? AVCaptureDeviceInput(device: device),
            camera.session.canAddInput(input)
        {
            camera.session.addInput(input)
            let output = AVCaptureMetadataOutput()
            if camera.session.canAddOutput(output) {
                camera.session.addOutput(output)
                output.setMetadataObjectsDelegate(context.coordinator, queue: .main)
                output.metadataObjectTypes = [.qr]
            }
        }
        if let layer = view.layer as? AVCaptureVideoPreviewLayer {
            layer.session = camera.session
            layer.videoGravity = .resizeAspectFill
        }
        camera.start()
        return view
    }

    func updateUIView(_: Preview, context _: Context) {}

    static func dismantleUIView(_: Preview, coordinator: Coordinator) {
        coordinator.camera.stop()
    }
}
