// Real mouse and key events for checking Tero in its real window (macOS).
// Build: swiftc -O scripts/qa-mouse.swift -o <scratch>/qa-mouse
// Needs Accessibility permission for the terminal that runs it.
// mouse drag x1 y1 x2 y2 | mouse dclick x y | mouse click x y
// mouse type <text> | mouse key <keycode> [cmd] [shift] [alt] [ctrl] (no modifier: a bare key, Esc is 53, Tab 48)
// mouse win <owner name> | mouse winpid <pid>: window bounds
// Points are global screen points (top-left origin).
import CoreGraphics
import Foundation

func post(_ type: CGEventType, _ p: CGPoint, clicks: Int64 = 1) {
    let e = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)!
    e.setIntegerValueField(.mouseEventClickState, value: clicks)
    e.post(tap: .cghidEventTap)
}
let a = CommandLine.arguments
let n = a.dropFirst(2).compactMap { Double($0) }
switch a[1] {
case "drag":
    let from = CGPoint(x: n[0], y: n[1]), to = CGPoint(x: n[2], y: n[3])
    post(.mouseMoved, from); usleep(80_000)
    post(.leftMouseDown, from); usleep(250_000)
    for i in 1...30 {
        let t = Double(i) / 30
        post(.leftMouseDragged, CGPoint(x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t))
        usleep(16_000)
    }
    usleep(500_000)
    post(.leftMouseUp, to)
case "via":
    // via x1 y1 xm ym hold_ms x2 y2: press, move to the middle, rest, go on, release.
    let a0 = CGPoint(x: n[0], y: n[1]), m = CGPoint(x: n[2], y: n[3]), b = CGPoint(x: n[5], y: n[6])
    post(.mouseMoved, a0); usleep(80_000)
    post(.leftMouseDown, a0); usleep(200_000)
    func glide(_ f: CGPoint, _ t: CGPoint) {
        for i in 1...25 {
            let k = Double(i) / 25
            post(.leftMouseDragged, CGPoint(x: f.x + (t.x - f.x) * k, y: f.y + (t.y - f.y) * k))
            usleep(16_000)
        }
    }
    glide(a0, m)
    let end = Date().addingTimeInterval(n[4] / 1000)
    while Date() < end { post(.leftMouseDragged, m); usleep(50_000) }
    glide(m, b)
    usleep(500_000)
    post(.leftMouseUp, b)
case "dclick":
    let p = CGPoint(x: n[0], y: n[1])
    post(.mouseMoved, p); usleep(80_000)
    post(.leftMouseDown, p, clicks: 1); post(.leftMouseUp, p, clicks: 1); usleep(80_000)
    post(.leftMouseDown, p, clicks: 2); post(.leftMouseUp, p, clicks: 2)
case "click":
    let p = CGPoint(x: n[0], y: n[1])
    post(.mouseMoved, p); usleep(80_000)
    post(.leftMouseDown, p); post(.leftMouseUp, p)
case "key":
    let code = CGKeyCode(n[0])
    var flags: CGEventFlags = []
    for m in a.dropFirst(3) {
        switch m {
        case "cmd": flags.insert(.maskCommand)
        case "shift": flags.insert(.maskShift)
        case "alt": flags.insert(.maskAlternate)
        case "ctrl": flags.insert(.maskControl)
        default: break
        }
    }
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!
        e.flags = flags
        e.post(tap: .cghidEventTap)
        usleep(30_000)
    }
case "type":
    // type <text>: each character as a key press carrying that text.
    for ch in a[2].utf16 {
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)!
            var c = ch
            e.keyboardSetUnicodeString(stringLength: 1, unicodeString: &c)
            e.post(tap: .cghidEventTap)
            usleep(15_000)
        }
    }
case "win":
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
    for w in list where (w["kCGWindowOwnerName"] as? String) == a[2] && (w["kCGWindowLayer"] as? Int) == 0 {
        let b = w["kCGWindowBounds"] as! [String: Double]
        print(Int(b["X"]!), Int(b["Y"]!), Int(b["Width"]!), Int(b["Height"]!))
    }
case "winpid":
    let pid = Int(n[0])
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
    for w in list where (w["kCGWindowOwnerPID"] as? Int) == pid && (w["kCGWindowLayer"] as? Int) == 0 {
        let b = w["kCGWindowBounds"] as! [String: Double]
        print(Int(b["X"]!), Int(b["Y"]!), Int(b["Width"]!), Int(b["Height"]!))
    }
default: break
}
