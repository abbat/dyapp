import Foundation

/// Per-identity local editor state; a prior peer-named root draft is copied once on first read.
struct ProfileDraftStore {
    // The legacy JSON contains only named UInt32 fields.
    private static let byteLimit = 64 * 1_024
    let root: URL
    let candidate: IdentityCandidate
    let peerId: String

    var file: URL {
        RustBridge.networkDirectory(root: root, candidate: candidate)
            .appendingPathComponent("profile-draft.json")
    }

    private var oldFile: URL { root.appendingPathComponent("profile-draft-\(peerId).json") }

    func load() throws -> [String: UInt32]? {
        let files = FileManager.default
        let current = file
        if files.fileExists(atPath: current.path) {
            return try JSONDecoder().decode([String: UInt32].self, from: read(current))
        }
        guard files.fileExists(atPath: oldFile.path) else { return nil }
        let data = try read(oldFile)
        let values = try JSONDecoder().decode([String: UInt32].self, from: data)
        try data.write(to: current, options: .atomic)
        return values
    }

    private func read(_ url: URL) throws -> Data {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        var bytes = Data()
        while let chunk = try handle.read(upToCount: Self.byteLimit + 1 - bytes.count),
            !chunk.isEmpty
        {
            guard chunk.count <= Self.byteLimit - bytes.count else {
                throw CocoaError(.fileReadCorruptFile)
            }
            bytes.append(chunk)
        }
        return bytes
    }

    func save(_ values: [String: UInt32]) throws {
        try JSONEncoder().encode(values).write(to: file, options: .atomic)
    }

    func save(_ values: [String: UInt32], birth: ProfileBirthParts) throws {
        try birth.validate()
        try save(birth.inserted(into: values))
    }
}
