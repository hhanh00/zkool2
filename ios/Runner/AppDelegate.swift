import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
  /// The launch screen laid over the app while its scene is not active.
  private var previewCover: UIView?

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    // The app switcher shows the screen as it was when the app stopped
    // being active, balance included (#1718). Cover it from the moment the
    // scene deactivates: covering only on entering the background is too
    // late for the switcher card.
    NotificationCenter.default.addObserver(
      self, selector: #selector(coverPreview(_:)),
      name: UIScene.willDeactivateNotification, object: nil)
    NotificationCenter.default.addObserver(
      self, selector: #selector(uncoverPreview(_:)),
      name: UIScene.didActivateNotification, object: nil)
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
  }

  @objc private func coverPreview(_ notification: Notification) {
    guard previewCover == nil,
      let scene = notification.object as? UIWindowScene,
      let window = scene.windows.first(where: \.isKeyWindow) ?? scene.windows.first,
      let cover = UIStoryboard(name: "LaunchScreen", bundle: nil)
        .instantiateInitialViewController()?.view
    else { return }
    cover.frame = window.bounds
    cover.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    window.addSubview(cover)
    previewCover = cover
  }

  @objc private func uncoverPreview(_ notification: Notification) {
    previewCover?.removeFromSuperview()
    previewCover = nil
  }
}
