// Things that Swift apps commonly do. Prints "ok" or "WRONG" for each.
import Foundation
import UIKit

func expect(_ what: String, _ ok: Bool) { print("\(what): \(ok ? "ok" : "WRONG")") }

struct Player: Codable, Equatable { var name: String; var score: Int; var items: [String]; var position: [Double]?; var level: Level }
enum Level: String, Codable, CaseIterable { case easy, hard }
class Animal { var name: String; init(_ n: String) { name = n }; func sound() -> String { "..." } }
final class Dog: Animal { override func sound() -> String { "Woof" } }
final class Box2<T> { var value: T; weak var other: Box2<T>?; let onEnd: () -> Void; init(_ v: T, _ e: @escaping () -> Void = {}) { value = v; onEnd = e }; deinit { onEnd() } }
final class Model: NSObject { @objc dynamic var count = 0; var url = URL(string: "https://example.com/a/b.png?x=1")!; var date = Date(timeIntervalSince1970: 0) }
@propertyWrapper struct Clamped { var v: Int; init(wrappedValue: Int) { v = wrappedValue }; var wrappedValue: Int { get { min(max(v, 0), 10) } set { v = newValue } } }
struct Settings { @Clamped var volume = 50 }
protocol Delegate: AnyObject { func done(_ n: Int) }
final class Listener: NSObject, Delegate { var got = 0; func done(_ n: Int) { got = n }; @objc func note(_ n: Notification) { got = n.userInfo?["n"] as? Int ?? -1 } }
actor Counter { var n = 0; func add() -> Int { n += 1; return n } }

func runChecks() {
    // Language
    let animals: [Animal] = [Dog("Rex"), Animal("?")]
    expect("classes", animals.map { $0.sound() } == ["Woof", "..."] && animals[0] is Dog)
    var ended = 0
    do { let a = Box2("a") { ended += 1 }, b = Box2("b") { ended += 1 }; a.other = b; b.other = a; expect("weak references", a.other?.value == "b") }
    expect("deinit", ended == 2)
    expect("property wrappers", Settings().volume == 10)
    expect("dynamic casts", (["a": 1, "b": [1, 2]] as [String: Any])["b"] as? [Int] == [1, 2])
    expect("mirrors", Mirror(reflecting: Player(name: "x", score: 1, items: [], position: nil, level: .easy)).children.count == 5)
    var set = Set([1, 2, 3]); set.formSymmetricDifference([3, 4]); expect("sets", set == [1, 2, 4])
    expect("strings", "Größe 👍🏽".count == 7 && "Größe".uppercased() == "GRÖSSE" && String("abc".reversed()) == "cba")
    expect("formatting", String(format: "%03d %.2f %@ %x", 7, 3.14159, "s", 255) == "007 3.14 s ff")

    // Foundation
    let player = Player(name: "Ann \"A\" ü", score: -5, items: ["sword", "map"], position: [1.5, 2], level: .hard)
    do {
        let data = try JSONEncoder().encode(player)
        expect("JSON", try JSONDecoder().decode(Player.self, from: data) == player)
        do { _ = try JSONDecoder().decode(Player.self, from: Data("{\"name\": 3}".utf8)); expect("JSON errors", false) } catch is DecodingError { expect("JSON errors", true) }
        let url = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("save.json")
        try data.write(to: url); expect("files", try Data(contentsOf: url) == data && FileManager.default.fileExists(atPath: url.path))
    } catch { print("JSON and files: WRONG \(error)") }
    expect("splitting", " a, b ,c ".trimmingCharacters(in: .whitespaces).components(separatedBy: ",").map { $0.trimmingCharacters(in: CharacterSet.whitespacesAndNewlines) } == ["a", "b", "c"])
    let d = UserDefaults.standard; d.set(["x": 5], forKey: "dict"); d.set("hi", forKey: "s"); d.set(true, forKey: "b")
    expect("user defaults", d.dictionary(forKey: "dict") as? [String: Int] == ["x": 5] && d.string(forKey: "s") == "hi" && d.bool(forKey: "b"))
    let model = Model(); expect("urls", model.url.lastPathComponent == "b.png" && model.url.host == "example.com" && model.url.pathExtension == "png")
    expect("dates", Date().timeIntervalSince(model.date) > 1_600_000_000 && Date(timeIntervalSinceNow: 5) > Date())
    let long = String(repeating: "long string ", count: 20) as NSString
    expect("bridging", long.length == 240 && long.range(of: "string").location == 5 && (["a", "b"] as NSArray).componentsJoined(by: "-") == "a-b" && (["k": "v"] as NSDictionary).allKeys.count == 1)
    var bytes = Data([1, 2, 3]); bytes.append(contentsOf: [4]); expect("data", bytes.count == 4 && bytes[1...2].reduce(0, +) == 5 && bytes.base64EncodedString() == "AQIDBA==")
    let listener = Listener(); NotificationCenter.default.addObserver(listener, selector: #selector(Listener.note), name: Notification.Name("n"), object: nil)
    NotificationCenter.default.post(name: Notification.Name("n"), object: nil, userInfo: ["n": 42]); expect("notifications", listener.got == 42)
    let attributed = NSAttributedString(string: "x", attributes: [.foregroundColor: UIColor.red, .font: UIFont.systemFont(ofSize: 12)]); expect("attributes", attributed.length == 1)
    expect("random", (0..<100).allSatisfy { _ in (1...6).contains(Int.random(in: 1...6)) })
    expect("enums", Level.allCases.count == 2 && Level(rawValue: "hard") == .hard)

    // Threads
    let queue = DispatchQueue(label: "q", qos: .userInitiated), group = DispatchGroup(); var sum = 0
    for i in 1...10 { queue.async(group: group) { sum += i } }
    group.wait(); expect("queues", sum == 55)
    let key = DispatchSpecificKey<Int>(); queue.setSpecific(key: key, value: 9); expect("queue values", queue.sync { DispatchQueue.getSpecific(key: key) } == 9)
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { expect("main queue", Thread.isMainThread) }
    Timer.scheduledTimer(withTimeInterval: 0.05, repeats: false) { _ in expect("timers", true) }
    let counter = Counter()
    Task { @MainActor in
        async let a = counter.add(), b = counter.add()
        let total = await a + b
        try? await Task.sleep(nanoseconds: 50_000_000)
        let squares = await withTaskGroup(of: Int.self) { g in for i in 1...4 { g.addTask { i * i } }; return await g.reduce(0, +) }
        expect("async/await", total == 3 && squares == 30 && Thread.isMainThread)
        print("all checks done")
    }
}
