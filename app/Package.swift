// swift-tools-version:5.10
import PackageDescription

let bindingsTarget = "\(Context.packageDirectory)/../bindings/target"

let package = Package(
    name: "Leviathan",
    platforms: [.macOS(.v14)],
    dependencies: [
        .package(url: "https://github.com/sparkle-project/Sparkle", exact: "2.11.2"),
    ],
    targets: [
        .systemLibrary(name: "leviathan_bindingsFFI", path: "Sources/LeviathanFFI"),
        .executableTarget(
            name: "Leviathan",
            dependencies: ["leviathan_bindingsFFI", .product(name: "Sparkle", package: "Sparkle")],
            path: "Sources/Leviathan",
            linkerSettings: [
                .unsafeFlags(["-L\(bindingsTarget)/debug"], .when(configuration: .debug)),
                .unsafeFlags(["-L\(bindingsTarget)/release"], .when(configuration: .release)),
                .unsafeFlags(["-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"]),
                .linkedLibrary("leviathan_bindings"),
                .linkedLibrary("iconv"),
                .linkedLibrary("z"),
                .linkedFramework("Security"),
                .linkedFramework("CoreFoundation"),
            ]
        ),
    ]
)
