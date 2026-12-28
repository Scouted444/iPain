import UIKit

protocol Shape { var area: Double { get }; var name: String { get } }
struct Circle: Shape { var r: Double; var area: Double { .pi * r * r }; var name: String { "circle" } }
struct Box: Shape { var w, h: Double; var area: Double { w * h }; var name: String { "box" } }
enum Problem: Error { case tooBig(Int) }
func check(_ n: Int) throws -> Int { if n > 3 { throw Problem.tooBig(n) }; return n * 2 }

final class ViewController: UIViewController {
    let label = UILabel(), button = UIButton(type: .system)
    var taps = 0 { didSet { label.text = "\(taps) taps in Swift" } }
    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .white
        label.text = "Hello from Swift"; label.font = .systemFont(ofSize: 26); label.textAlignment = .center
        button.setTitle("Tap me", for: .normal); button.addTarget(self, action: #selector(tap), for: .touchUpInside)
        for v in [label, button] { v.translatesAutoresizingMaskIntoConstraints = false; view.addSubview(v) }
        NSLayoutConstraint.activate([label.centerXAnchor.constraint(equalTo: view.centerXAnchor), label.centerYAnchor.constraint(equalTo: view.centerYAnchor), button.topAnchor.constraint(equalTo: label.bottomAnchor, constant: 20), button.centerXAnchor.constraint(equalTo: view.centerXAnchor)])
    }
    @objc func tap() { taps += 1; print("tapped \(taps)") }
}
@main final class AppDelegate: UIResponder, UIApplicationDelegate {
    var window: UIWindow?
    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {
        let shapes: [Shape] = [Circle(r: 2), Box(w: 3, h: 4)]
        print(shapes.map { "\($0.name) \($0.area)" }.joined(separator: ", "))
        var d: [String: Int] = [:]; for w in "a b a c b a".split(separator: " ") { d[String(w), default: 0] += 1 }
        print(d.sorted { $0.key < $1.key })
        do { print(try check(2)); print(try check(9)) } catch { print("caught \(error)") }
        runChecks()
        window = UIWindow(frame: UIScreen.main.bounds); window?.rootViewController = ViewController(); window?.makeKeyAndVisible()
        return true
    }
}
