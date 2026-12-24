// Certificates: those of the system, and one of a server's own only once the person has compared its
// print, which is then kept for that address. Nothing is followed to another address.
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

#if canImport(Security)
    import CryptoKit
    import Security
    import os
#endif

/// Looks after the connections of a `Door`.
final class Gate: NSObject, URLSessionTaskDelegate {
    private let pinned: String?
    /// Only looking: what a server shows is noted and never trusted, so nothing is sent to it.
    private let looking: Bool

    init(pinned: String?, looking: Bool = false) {
        self.pinned = pinned
        self.looking = looking
    }

    func urlSession(
        _: URLSession,
        task _: URLSessionTask,
        willPerformHTTPRedirection _: HTTPURLResponse,
        newRequest _: URLRequest,
        completionHandler: @escaping @Sendable (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }

    #if canImport(Security)
        private let shown = OSAllocatedUnfairLock<String?>(initialState: nil)

        var seen: String? { shown.withLock { $0 } }

        func urlSession(
            _: URLSession,
            didReceive challenge: URLAuthenticationChallenge,
            completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
        ) {
            guard let trust = challenge.protectionSpace.serverTrust else {
                return completionHandler(.performDefaultHandling, nil)
            }
            let print = (SecTrustCopyCertificateChain(trust) as? [SecCertificate])?.first.map(printOf)
            if looking {
                shown.withLock { $0 = print }
                completionHandler(.cancelAuthenticationChallenge, nil)
            } else if let pinned, print == pinned {
                completionHandler(.useCredential, URLCredential(trust: trust))
            } else {
                completionHandler(.performDefaultHandling, nil)
            }
        }
    #endif
}

#if canImport(Security)
    /// As the web and the Android app write it: the SHA-256 of the certificate, byte by byte.
    func printOf(_ certificate: SecCertificate) -> String {
        SHA256.hash(data: SecCertificateCopyData(certificate) as Data).map { String(format: "%02X", $0) }.joined(
            separator: ":")
    }
#endif

private let certificateRefusals: Set<URLError.Code> = [
    .serverCertificateUntrusted, .serverCertificateHasBadDate, .serverCertificateHasUnknownRoot,
    .serverCertificateNotYetValid, .secureConnectionFailed,
]

func refusedCertificate(_ error: any Error) -> Bool {
    (error as? URLError).map { certificateRefusals.contains($0.code) } ?? false
}

/// The print of what a server shows, for the person to compare.
func certificatePrint(of origin: String) async -> String? {
    #if canImport(Security)
        guard let url = URL(string: origin) else { return nil }
        let gate = Gate(pinned: nil, looking: true)
        let session = URLSession(configuration: .ephemeral, delegate: gate, delegateQueue: nil)
        defer { session.finishTasksAndInvalidate() }
        // It always fails: what is looked for is seen on the way.
        _ = try? await session.data(from: url)
        return gate.seen
    #else
        return nil
    #endif
}
