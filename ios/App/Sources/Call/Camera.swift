// The camera of a call: on only while its button is, and only while its screen is seen. Looked at once a
// second and sent only when it changed. Nothing of it is written anywhere.
@preconcurrency import AVFoundation
import AnarchyShared
@preconcurrency import CoreImage
import ImageIO
import SwiftUI

private let longestSide = 1280.0
/// The picture as compared with the one sent before it.
private let comparedWidth = 160
private let comparedHeight = 90

/// The camera at the back of the telephone, giving the pictures to be sent.
final class Lens: NSObject, Sendable {
    let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "lens")
    private let send: @Sendable (Data) -> Void
    // Only `queue` touches the two below.
    nonisolated(unsafe) private var showing = Showing()
    private let context = CIContext()

    init(send: @escaping @Sendable (Data) -> Void) {
        self.send = send
    }

    /// Opens it, and says `failed` for a telephone without one at the back or when it cannot be used.
    func start(failed: @escaping @MainActor @Sendable () -> Void) {
        queue.async { [self] in
            guard open() else {
                Task { @MainActor in failed() }
                return
            }
            session.startRunning()
        }
    }

    func stop() {
        queue.async { [self] in session.stopRunning() }
    }

    /// The next look sends, changed or not: what the server kept went with the connection.
    func forget() {
        queue.async { [self] in showing.forget() }
    }

    private func open() -> Bool {
        guard session.inputs.isEmpty else { return true }
        session.beginConfiguration()
        defer { session.commitConfiguration() }
        // The sound is the call's: the camera leaves it as it is.
        session.automaticallyConfiguresApplicationAudioSession = false
        if session.canSetSessionPreset(.hd1280x720) { session.sessionPreset = .hd1280x720 }
        guard let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back),
            let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input)
        else { return false }
        session.addInput(input)
        let output = AVCaptureVideoDataOutput()
        output.alwaysDiscardsLateVideoFrames = true
        output.setSampleBufferDelegate(self, queue: queue)
        guard session.canAddOutput(output) else { return false }
        session.addOutput(output)
        // The telephone is held upright.
        if let connection = output.connection(with: .video), connection.isVideoRotationAngleSupported(90) {
            connection.videoRotationAngle = 90
        }
        return true
    }

    /// The brightness of each point of the picture made small.
    private func seen(_ picture: CIImage) -> [UInt8] {
        let small = picture.transformed(
            by: CGAffineTransform(
                scaleX: Double(comparedWidth) / picture.extent.width,
                y: Double(comparedHeight) / picture.extent.height))
        var points = [UInt8](repeating: 0, count: comparedWidth * comparedHeight)
        context.render(
            small, toBitmap: &points, rowBytes: comparedWidth,
            bounds: CGRect(x: 0, y: 0, width: comparedWidth, height: comparedHeight), format: .L8,
            colorSpace: CGColorSpaceCreateDeviceGray())
        return points
    }
}

extension Lens: AVCaptureVideoDataOutputSampleBufferDelegate {
    func captureOutput(_: AVCaptureOutput, didOutput sample: CMSampleBuffer, from _: AVCaptureConnection) {
        guard showing.looks(at: Int64(ProcessInfo.processInfo.systemUptime * 1000)),
            let buffer = CMSampleBufferGetImageBuffer(sample)
        else { return }
        let whole = CIImage(cvImageBuffer: buffer)
        let scale = min(1, longestSide / max(whole.extent.width, whole.extent.height))
        let picture = whole.transformed(by: CGAffineTransform(scaleX: scale, y: scale))
        guard showing.sends(seen(picture)), let colors = CGColorSpace(name: CGColorSpace.sRGB) else { return }
        let quality = CIImageRepresentationOption(rawValue: kCGImageDestinationLossyCompressionQuality as String)
        let jpeg = fitting { tried in
            context.jpegRepresentation(of: picture, colorSpace: colors, options: [quality: Double(tried) / 100])
        }
        if let jpeg { send(jpeg) }
    }
}

/// What the camera sees, as it sees it.
struct LensView: UIViewRepresentable {
    let lens: Lens

    func makeUIView(context _: Context) -> PreviewView {
        let view = PreviewView()
        view.preview?.session = lens.session
        view.preview?.videoGravity = .resizeAspectFill
        return view
    }

    func updateUIView(_: PreviewView, context _: Context) {}

    final class PreviewView: UIView {
        override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }
        var preview: AVCaptureVideoPreviewLayer? { layer as? AVCaptureVideoPreviewLayer }
    }
}
