// swift-tools-version:5.10
import PackageDescription

let coreLib = "\(Context.packageDirectory)/../core/target/release"

let package = Package(
    name: "Leviathan",
    platforms: [.macOS(.v14)],
    dependencies: [
        .package(url: "https://github.com/sparkle-project/Sparkle", exact: "2.11.0"),
    ],
    targets: [
        .systemLibrary(name: "CLeviathan", path: "Sources/CLeviathan"),
        .executableTarget(
            name: "Leviathan",
            dependencies: ["CLeviathan", .product(name: "Sparkle", package: "Sparkle")],
            path: "Sources/Leviathan",
            linkerSettings: [
                .unsafeFlags(["-L\(coreLib)", "-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"]),
                .linkedLibrary("leviathan_core"),
                .linkedLibrary("iconv"),
                .linkedLibrary("z"),
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
    ]
)
