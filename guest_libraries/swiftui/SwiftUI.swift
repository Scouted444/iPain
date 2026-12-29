/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
// The part of SwiftUI that starts an app and shows one UIKit view in it. Written
// from scratch, following its public interface. Game engines use SwiftUI just
// for this, and do everything else with UIKit. There's no layout: what's shown
// always fills the screen.
import UIKit

// What the hidden functions of `View` work with. Instead of a graph of
// attributes, a view is simply turned into a UIView once.
public struct _GraphValue<Value> {
    let value: Value
}
public struct _ViewInputs {}
public struct _ViewOutputs {
    let view: UIView?
}
public struct _ViewListInputs {}
public struct _ViewListOutputs {
    let view: UIView?
}
public struct _ViewListCountInputs {}

@MainActor @preconcurrency public protocol View {
    static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs
    static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs
    static func _viewListCount(inputs: _ViewListCountInputs) -> Int?
    associatedtype Body: View
    @ViewBuilder @MainActor @preconcurrency var body: Self.Body { get }
}
extension View {
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        if Body.self == Never.self { return _ViewOutputs(view: nil) }
        return Body._makeView(view: _GraphValue(value: view.value.body), inputs: inputs)
    }
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs {
        _ViewListOutputs(view: _makeView(view: view, inputs: _ViewInputs()).view)
    }
    public static func _viewListCount(inputs: _ViewListCountInputs) -> Int? { nil }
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
    public static func _makeView(view: _GraphValue<Text>, inputs: _ViewInputs) -> _ViewOutputs {
        let label = UILabel()
        label.text = view.value.string
        label.textAlignment = .center
        label.numberOfLines = 0
        return _ViewOutputs(view: label)
    }
}

// === Modifiers ===
@MainActor @preconcurrency public protocol ViewModifier {
    associatedtype Body: View
}
@frozen public struct ModifiedContent<Content, Modifier> {
    public var content: Content
    public var modifier: Modifier
    @inlinable public init(content: Content, modifier: Modifier) {
        self.content = content
        self.modifier = modifier
    }
}
extension ModifiedContent: View where Content: View, Modifier: ViewModifier {
    public typealias Body = Never
    public var body: Never { fatalError() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        Content._makeView(view: _GraphValue(value: view.value.content), inputs: inputs)
    }
}
@frozen public enum Edge: Int8, CaseIterable {
    case top, leading, bottom, trailing
    @frozen public struct Set: OptionSet {
        public let rawValue: Int8
        public init(rawValue: Int8) { self.rawValue = rawValue }
        public static let top = Set(rawValue: 1)
        public static let leading = Set(rawValue: 2)
        public static let bottom = Set(rawValue: 4)
        public static let trailing = Set(rawValue: 8)
        public static let all = Set(rawValue: 15)
        public static let horizontal = Set(rawValue: 10)
        public static let vertical = Set(rawValue: 5)
    }
}
@frozen public struct SafeAreaRegions: OptionSet {
    public let rawValue: UInt
    @inlinable public init(rawValue: UInt) { self.rawValue = rawValue }
    public static let container = SafeAreaRegions(rawValue: 1)
    public static let keyboard = SafeAreaRegions(rawValue: 2)
    public static let all = SafeAreaRegions(rawValue: .max)
}
@frozen public struct _SafeAreaRegionsIgnoringLayout: ViewModifier {
    public typealias Body = Never
    public var regions: SafeAreaRegions
    public var edges: Edge.Set
    @inlinable public init(regions: SafeAreaRegions, edges: Edge.Set) {
        self.regions = regions
        self.edges = edges
    }
}
@frozen public struct _SafeAreaIgnoringLayout: ViewModifier {
    public typealias Body = Never
    public var edges: Edge.Set
    @inlinable public init(edges: Edge.Set = .all) { self.edges = edges }
}
extension View {
    @inlinable public func ignoresSafeArea(_ regions: SafeAreaRegions = .all, edges: Edge.Set = .all) -> some View {
        ModifiedContent(content: self, modifier: _SafeAreaRegionsIgnoringLayout(regions: regions, edges: edges))
    }
    @inlinable public func edgesIgnoringSafeArea(_ edges: Edge.Set) -> some View {
        ModifiedContent(content: self, modifier: _SafeAreaIgnoringLayout(edges: edges))
    }
}

// === UIKit views in SwiftUI ===
@frozen public struct ProposedViewSize: Equatable {
    public var width: CGFloat?
    public var height: CGFloat?
    @inlinable public init(width: CGFloat?, height: CGFloat?) {
        self.width = width
        self.height = height
    }
}
public struct _ProposedSize {}
public struct _LayoutTraits {}
public struct _PlatformViewRepresentableLayoutOptions {}
public enum _IdentifiedViewTree {
    case empty
}
@MainActor @preconcurrency public struct UIViewRepresentableContext<Representable> where Representable: UIViewRepresentable {
    public let coordinator: Representable.Coordinator
}
@MainActor @preconcurrency public protocol UIViewRepresentable: View where Body == Never {
    associatedtype UIViewType: UIView
    associatedtype Coordinator = Void
    typealias Context = UIViewRepresentableContext<Self>
    func makeUIView(context: Context) -> UIViewType
    func updateUIView(_ uiView: UIViewType, context: Context)
    static func dismantleUIView(_ uiView: UIViewType, coordinator: Coordinator)
    func makeCoordinator() -> Coordinator
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIViewType, context: Context) -> CGSize?
    func _identifiedViewTree(in uiView: UIViewType) -> _IdentifiedViewTree
    func _overrideSizeThatFits(_ size: inout CGSize, in proposedSize: _ProposedSize, uiView: UIViewType)
    func _overrideLayoutTraits(_ layoutTraits: inout _LayoutTraits, for uiView: UIViewType)
    static func _modifyBridgedViewInputs(_ inputs: inout _ViewInputs)
    static func _layoutOptions(_ provider: UIViewType) -> _PlatformViewRepresentableLayoutOptions
}
extension UIViewRepresentable where Coordinator == Void {
    public func makeCoordinator() {}
}
extension UIViewRepresentable {
    public static func dismantleUIView(_ uiView: UIViewType, coordinator: Coordinator) {}
    public func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIViewType, context: Context) -> CGSize? { nil }
    public func _identifiedViewTree(in uiView: UIViewType) -> _IdentifiedViewTree { .empty }
    public func _overrideSizeThatFits(_ size: inout CGSize, in proposedSize: _ProposedSize, uiView: UIViewType) {}
    public func _overrideLayoutTraits(_ layoutTraits: inout _LayoutTraits, for uiView: UIViewType) {}
    public static func _modifyBridgedViewInputs(_ inputs: inout _ViewInputs) {}
    public static func _layoutOptions(_ provider: UIViewType) -> _PlatformViewRepresentableLayoutOptions { .init() }
    public static func _makeView(view: _GraphValue<Self>, inputs: _ViewInputs) -> _ViewOutputs {
        let representable = view.value
        let context = Context(coordinator: representable.makeCoordinator())
        let made = representable.makeUIView(context: context)
        representable.updateUIView(made, context: context)
        return _ViewOutputs(view: made)
    }
    public static func _makeViewList(view: _GraphValue<Self>, inputs: _ViewListInputs) -> _ViewListOutputs {
        _ViewListOutputs(view: _makeView(view: view, inputs: _ViewInputs()).view)
    }
    public var body: Never { fatalError() }
}

// === SwiftUI views in UIKit ===
@MainActor @preconcurrency open class UIHostingController<Content>: UIViewController where Content: View {
    public var rootView: Content {
        didSet { if isViewLoaded { show() } }
    }
    public init(rootView: Content) {
        self.rootView = rootView
        super.init(nibName: nil, bundle: nil)
    }
    public init?(coder aDecoder: NSCoder, rootView: Content) {
        self.rootView = rootView
        super.init(coder: aDecoder)
    }
    @objc required dynamic public init?(coder aDecoder: NSCoder) {
        fatalError("init(coder:) has to be replaced")
    }
    open override func loadView() {
        view = UIView(frame: UIScreen.main.bounds)
        view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        show()
    }
    private func show() {
        for old in view.subviews { old.removeFromSuperview() }
        guard let made = Content._makeView(view: _GraphValue(value: rootView), inputs: _ViewInputs()).view else { return }
        made.frame = view.bounds
        made.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(made)
    }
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
