// The mark of a company as it published it, from web/src/brands, as web/src/ui/BrandMark.svelte.
import AnarchyShared
import SwiftUI
import UIKit

private let roundedShare = 0.24

/// The picture of a mark, by the name `brandOf` gives.
func brandPicture(_ brand: String) -> UIImage? {
    Bundle.main.url(forResource: "brand_\(brand)", withExtension: "webp").flatMap {
        UIImage(contentsOfFile: $0.path)
    }
}

/// The mark or, where there is none, `other`: the drawing of what the thing is. The name is always written
/// beside it, so VoiceOver says nothing of it.
struct BrandMark<Other: View>: View {
    let brand: String?
    var size = 36.0
    @ViewBuilder let other: Other

    var body: some View {
        if let picture = brand.flatMap(brandPicture) {
            MarkPicture(picture: picture, size: size)
        } else {
            other
        }
    }
}

/// A picture that is somebody's mark, rounded inside a thin line.
struct MarkPicture: View {
    let picture: UIImage
    let size: Double

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: size * roundedShare)
        Image(uiImage: picture)
            .resizable()
            .scaledToFit()
            .frame(width: size, height: size)
            .clipShape(shape)
            .overlay(shape.strokeBorder(Tint.line))
            .accessibilityHidden(true)
    }
}
