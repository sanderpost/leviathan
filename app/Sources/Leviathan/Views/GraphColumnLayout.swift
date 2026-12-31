import Foundation

/// Thin Swift wrapper around the shared core collapse rules.
enum GraphColumnLayout {
    static let gearWidth: Float = 24

    static func collapse(
        available: CGFloat,
        refs: CGFloat,
        graph: CGFloat,
        author: CGFloat,
        date: CGFloat,
        sha: CGFloat,
        showRefs: Bool,
        showGraph: Bool,
        showAuthor: Bool,
        showDate: Bool,
        showSha: Bool
    ) -> GraphColumnCollapse {
        collapseGraphColumns(input: GraphColumnCollapseInput(
            available: Float(available),
            gear: gearWidth,
            refs: Float(refs),
            graph: Float(graph),
            author: Float(author),
            message: 0,
            date: Float(date),
            sha: Float(sha),
            showRefs: showRefs,
            showGraph: showGraph,
            showAuthor: showAuthor,
            showDate: showDate,
            showSha: showSha
        ))
    }
}

extension GraphHeaderMode {
    var isIcon: Bool { self == .icon }
}
