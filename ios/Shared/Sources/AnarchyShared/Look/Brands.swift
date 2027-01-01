// The marks of companies, given by the rules of web/src/ui/brands.ts. The pictures are those of web/src/brands.
import Foundation

/// The mark of a program, of a tool or of a service the program knows, by the name of its file.
public func brandOf(_ known: String) -> String? {
    let name = brandAliases[known] ?? known
    return brandNames.contains(name) ? name : nil
}

/// The mark of who answers at an address. The name the person gave it proves nothing.
public func brandAt(_ address: String) -> String? {
    guard let host = URLComponents(string: address)?.host?.lowercased() else { return nil }
    return brandHosts.first { host == $0.key || host.hasSuffix(".\($0.key)") }.flatMap { brandOf($0.value) }
}

extension AccountLimit {
    /// Whose the account is: of its program, or of the service that answers for it.
    public var brand: String? { engine.flatMap(brandOf) ?? address.flatMap(brandAt) }
}
