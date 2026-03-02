// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "SwiftDeepFilterNet",
    platforms: [
        .iOS("16.4"),
        .macOS("14.0")
    ],
    products: [
        .library(
            name: "SwiftDeepFilterNet",
            targets: ["SwiftDeepFilterNet"]
        )
    ],
    targets: [
        .target(
            name: "SwiftDeepFilterNet",
            dependencies: ["deepfilternet"]
        ),
        .binaryTarget(
            name: "deepfilternet",
            url: "https://github.com/Danztee/SwiftDeepFilterNet/releases/download/1.0.0/deepfilternet.xcframework.zip",
            checksum: "9e38d1fc4b46fdfcb915b252ee51736b9d0fdb331bd49de16bdefbbc88355a5b"
        )
    ]
)
