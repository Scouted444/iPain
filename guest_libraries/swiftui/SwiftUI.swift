/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The part of SwiftUI that starts an app. Written from scratch, following its
// public interface. Game engines use SwiftUI just for this, and do everything
// else with UIKit. It can't show any views.
import UIKit

@MainActor @preconcurrency public protocol View {
    associatedtype Body: View
    @ViewBuilder @MainActor @preconcurrency var body: Self.Body { get }
}
extension Never: View {
    public var body: Never { fatalError() }
}
@frozen public struct EmptyView: View {
    public typealias Body = Never
    public init() {}
    public var body: Never { fatalError() }
}
@resultBuilder public struct ViewBuilder {
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: View { content }
    public static func buildBlock() -> EmptyView { EmptyView() }
    public static func buildBlock<Content>(_ content: Content) -> Content where Content: View { content }
}
@frozen public struct Text: View {
    let string: String
    public init<S>(_ content: S) where S: StringProtocol { string = String(content) }
    public typealias Body = Never
    public var body: Never { fatalError() }
}

@MainActor @preconcurrency public protocol Scene {
    associatedtype Body: Scene
    @SceneBuilder @MainActor @preconcurrency var body: Self.Body { get }
}
extension Never: Scene {}
@resultBuilder public struct SceneBuilder {
    public static func buildExpression<Content>(_ content: Content) -> Content where Content: Scene { content }
    public static func buildBlock<Content>(_ content: Content) -> Content where Content: Scene { content }
}
public struct WindowGroup<Content>: Scene where Content: View {
    public init(id: String, @ViewBuilder makeContent: @escaping () -> Content) {}
    public init(id: String?, title: Text?, @ViewBuilder lazyContent: @escaping () -> Content) {}
    public init(@ViewBuilder content: () -> Content) {}
    public typealias Body = Never
    public var body: Never { fatalError() }
}

public protocol DynamicProperty {}

private var delegateClass: AnyClass?

@MainActor @preconcurrency @propertyWrapper
public struct UIApplicationDelegateAdaptor<DelegateType>: DynamicProperty where DelegateType: NSObject, DelegateType: UIApplicationDelegate {
    @MainActor @preconcurrency public var wrappedValue: DelegateType {
        UIApplication.shared.delegate as! DelegateType
    }
    @MainActor @preconcurrency public init(_ delegateType: DelegateType.Type = DelegateType.self) {
        delegateClass = delegateType
    }
}

@MainActor @preconcurrency public protocol App {
    associatedtype Body: Scene
    @SceneBuilder @MainActor @preconcurrency var body: Self.Body { get }
    @MainActor @preconcurrency init()
}

/// For apps that need more than what's here
final class NoViews: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        fatalError("this app uses SwiftUI for its interface, which iPain doesn't have")
    }
}

extension App {
    @MainActor @preconcurrency public static func main() {
        _ = Self()
        let name = NSStringFromClass(delegateClass ?? NoViews.self)
        _ = UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, name)
    }
}
