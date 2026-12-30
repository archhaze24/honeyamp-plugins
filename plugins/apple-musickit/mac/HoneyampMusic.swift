import AppKit
import MusicKit

private struct Command: Decodable {
    let command: String
    let ids: [String]?
    let position_ms: UInt64?
}

private enum Failure: String, Error {
    case authorization, subscription, catalog, setup, playback
}

private struct UnavailableSong: Error {
    let id: String
}

@MainActor
private final class Session {
    private let player = ApplicationMusicPlayer.shared
    private var songs: [Song] = []
    private var ready = false
    private var acquired = false
    private var started = false

    func close() -> Never {
        if acquired { player.stop() }
        exit(0)
    }

    private func prepare() async throws {
        guard !ready else { throw Failure.setup }
        if MusicAuthorization.currentStatus == .notDetermined {
            NSApp.activate()
        }
        guard await MusicAuthorization.request() == .authorized else { throw Failure.authorization }
        do {
            let subscription = try await MusicSubscription.current
            guard subscription.canPlayCatalogContent else { throw Failure.subscription }
            ready = true
        } catch let failure as Failure {
            throw failure
        } catch {
            throw Failure.setup
        }
    }

    private func lookup(_ ids: [String]) async throws -> [Song] {
        guard (1...100).contains(ids.count), Set(ids).count == ids.count,
              ids.allSatisfy({ UInt64($0) != nil }) else { throw Failure.catalog }
        var selection: [Song] = []
        for start in stride(from: 0, to: ids.count, by: 25) {
            let batch = ids[start..<min(start + 25, ids.count)]
            let request = MusicCatalogResourceRequest<Song>(
                matching: \.id, memberOf: batch.map { MusicItemID($0) }
            )
            let response = try await request.response()
            // Catalog ordering and availability can differ from the selected storefront.
            for id in batch {
                guard let song = response.items.first(where: { $0.id.rawValue == id }),
                      song.playParameters != nil else { throw UnavailableSong(id: id) }
                selection.append(song)
            }
        }
        return selection
    }

    private func report(_ song: Song) -> [String: Any] {
        let seconds = acquired ? player.playbackTime : 0
        let position = seconds.isFinite ? Int(min(604800, max(0, seconds)) * 1000) : 0
        var state: [String: Any] = [
            "id": song.id.rawValue, "title": song.title, "artist": song.artistName,
            "album": song.albumTitle ?? "", "position_ms": position,
            "playing": acquired && player.state.playbackStatus == .playing
        ]
        if let duration = song.duration, duration.isFinite, duration > 0, duration <= 604800 {
            state["duration_ms"] = Int(duration * 1000)
        }
        return state
    }

    func handle(_ input: Command) async throws -> [String: Any] {
        if input.command == "prepare" {
            try await prepare()
            return ["idle": true]
        }
        guard MusicAuthorization.currentStatus == .authorized else { throw Failure.authorization }
        if input.command == "acquired" {
            guard ready, !acquired else { throw Failure.playback }
            acquired = true
            return ["idle": true]
        }
        guard acquired else { throw Failure.playback }
        if input.command == "load" || input.command == "append" {
            let selection = try await lookup(input.ids ?? [])
            if input.command == "append" && !songs.isEmpty {
                guard selection.count == 1, songs.count < 100,
                      !songs.contains(where: { $0.id == selection[0].id }) else { throw Failure.catalog }
                try await player.queue.insert(selection[0], position: .tail)
                songs.append(selection[0])
            } else {
                if !songs.isEmpty { player.stop() }
                started = false
                songs = selection
                player.queue = ApplicationMusicPlayer.Queue(for: songs)
                player.state.repeatMode = MusicPlayer.RepeatMode.none
                player.state.shuffleMode = .off
                try await player.prepareToPlay()
            }
        } else {
            if songs.isEmpty && input.command == "status" { return ["idle": true] }
            switch input.command {
            case "play":
                try await player.play()
                started = true
            case "pause":
                player.pause()
            case "seek":
                guard let ms = input.position_ms, ms <= 604800000 else { throw Failure.playback }
                player.playbackTime = Double(ms) / 1000
            case "previous", "next":
                guard case let .song(current)? = player.queue.currentEntry?.item else {
                    throw Failure.playback
                }
                let paused = player.state.playbackStatus != .playing
                if input.command == "previous" {
                    if current.id == songs.first?.id {
                        player.playbackTime = 0
                    } else {
                        try await player.skipToPreviousEntry()
                    }
                } else {
                    if current.id == songs.last?.id {
                        player.stop()
                        return ["ended": true]
                    }
                    try await player.skipToNextEntry()
                }
                if paused { player.pause() }
            case "status":
                break
            default:
                throw Failure.playback
            }
        }
        if started && player.state.playbackStatus == .stopped { return ["ended": true] }
        guard case let .song(song)? = player.queue.currentEntry?.item,
              songs.contains(where: { $0.id == song.id }) else { throw Failure.playback }
        return report(song)
    }
}

@main
struct HoneyampMusic {
    @MainActor static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let session = Session()
        // The parent sends one request at a time. EOF must still interrupt an authorization prompt.
        DispatchQueue.global().async {
            while let line = readLine() {
                guard line.utf8.count <= 4096,
                      let input = try? JSONDecoder().decode(Command.self, from: Data(line.utf8)),
                      input.command != "stop" else { break }
                Task { @MainActor in
                    let result: [String: Any]
                    do {
                        result = try await session.handle(input)
                    } catch let song as UnavailableSong {
                        result = ["error": "catalog", "id": song.id]
                    } catch {
                        result = ["error": ((error as? Failure) ?? .playback).rawValue]
                    }
                    guard var data = try? JSONSerialization.data(withJSONObject: result) else { session.close() }
                    data.append(10)
                    do { try FileHandle.standardOutput.write(contentsOf: data) }
                    catch { session.close() }
                }
            }
            Task { @MainActor in session.close() }
        }
        app.run()
    }
}
