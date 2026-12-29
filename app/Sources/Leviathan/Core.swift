import Foundation

struct CoreError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

/// Bridge to the Rust core. Calls run off the main thread.
enum Core {
    static func call<T>(_ work: @escaping @Sendable () throws -> T) async throws -> T {
        try await Task.detached(priority: .userInitiated) {
            do { return try work() }
            catch let GitError.Failed(message) { throw CoreError(message: message) }
        }.value
    }
}
