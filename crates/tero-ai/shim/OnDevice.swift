// The bridge to the system's own language model, as a small library with
// a C interface. The app opens it only when AI is first used
// (provider/on_device.rs), so Tero itself links nothing from Swift and
// still runs on systems without the model.
//
// Built by scripts/build-on-device.sh.
import Foundation
import FoundationModels

/// 0 ready, 1 this Mac can't run it, 2 turned off, 3 still preparing,
/// 4 unavailable for another reason.
@_cdecl("tero_on_device_availability")
public func availability() -> Int32 {
    switch SystemLanguageModel.default.availability {
    case .available: return 0
    case .unavailable(.deviceNotEligible): return 1
    case .unavailable(.appleIntelligenceNotEnabled): return 2
    case .unavailable(.modelNotReady): return 3
    case .unavailable: return 4
    }
}

/// What `Reply` is told: the answer so far (whole, UTF-8), or the end.
private enum Tell {
    static let text: Int32 = 0
    static let done: Int32 = 1
    static let stopped: Int32 = 2
    static let tooLong: Int32 = 3
    static let refused: Int32 = 4
    static let unavailable: Int32 = 5
    static let failed: Int32 = 6
}

/// `context`, a `Tell`, and the text (null but for `Tell.text`). Called
/// off the main thread, one call at a time; a call with anything but
/// `Tell.text` is the last.
public typealias Reply = @convention(c) (UnsafeMutableRawPointer?, Int32, UnsafePointer<CChar>?) -> Void

private struct Sink: @unchecked Sendable {
    let context: UnsafeMutableRawPointer?
    let reply: Reply
}

private final class Running {
    let task: Task<Void, Never>
    init(_ task: Task<Void, Never>) { self.task = task }
}

/// Starts an answer. The handle returned must be given to
/// `tero_on_device_release` exactly once, which also stops it.
@_cdecl("tero_on_device_start")
public func start(
    _ system: UnsafePointer<CChar>, _ user: UnsafePointer<CChar>,
    _ context: UnsafeMutableRawPointer?, _ reply: @escaping Reply
) -> UnsafeMutableRawPointer {
    let system = String(cString: system)
    let user = String(cString: user)
    let sink = Sink(context: context, reply: reply)
    let task = Task.detached(priority: .userInitiated) {
        var end = Tell.done
        do {
            // A session per request: nothing is remembered between them,
            // and nothing stays in memory after.
            let session = LanguageModelSession(instructions: system)
            // The most likely words every time: a command should not vary.
            let options = GenerationOptions(sampling: .greedy)
            for try await part in session.streamResponse(to: user, options: options) {
                if Task.isCancelled { break }
                part.content.withCString { sink.reply(sink.context, Tell.text, $0) }
            }
            if Task.isCancelled { end = Tell.stopped }
        } catch {
            end = Task.isCancelled ? Tell.stopped : reason(error)
        }
        sink.reply(sink.context, end, nil)
    }
    return Unmanaged.passRetained(Running(task)).toOpaque()
}

@_cdecl("tero_on_device_release")
public func release(_ handle: UnsafeMutableRawPointer) {
    Unmanaged<Running>.fromOpaque(handle).takeRetainedValue().task.cancel()
}

private func reason(_ error: any Error) -> Int32 {
    // macOS 27 throws its own error types; macOS 26 the older one.
    #if compiler(>=6.4)
    if #available(macOS 27.0, *) {
        if let e = error as? LanguageModelError {
            switch e {
            case .contextSizeExceeded: return Tell.tooLong
            case .guardrailViolation, .refusal: return Tell.refused
            default: return Tell.failed
            }
        }
        if error is SystemLanguageModel.Error { return Tell.unavailable }
    }
    #endif
    guard let e = error as? LanguageModelSession.GenerationError else { return Tell.failed }
    switch e {
    case .exceededContextWindowSize: return Tell.tooLong
    case .guardrailViolation, .refusal: return Tell.refused
    case .assetsUnavailable: return Tell.unavailable
    default: return Tell.failed
    }
}
