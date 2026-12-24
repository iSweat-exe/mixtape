import UIKit
import WebKit

/// A web page over the whole application, for a sign-in. It closes by itself once back on
/// `site` with a session, and answers its cookies; closed by the user, it answers nil.
/// Nothing of the visit is kept: the store of the web view only lives in memory.
final class SignInScreen: UIViewController, WKNavigationDelegate,
  UIAdaptivePresentationControllerDelegate
{
  private let url: URL
  private let site: String
  private var done: ((String?) -> Void)?
  private let web: WKWebView

  init(url: URL, site: String, done: @escaping (String?) -> Void) {
    self.url = url
    self.site = site
    self.done = done
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    web = WKWebView(frame: .zero, configuration: configuration)
    super.init(nibName: nil, bundle: nil)
  }

  required init?(coder: NSCoder) {
    fatalError("not made from a storyboard")
  }

  override func loadView() {
    web.navigationDelegate = self
    view = web
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    navigationItem.leftBarButtonItem = UIBarButtonItem(
      barButtonSystemItem: .cancel, target: self, action: #selector(cancel))
    web.load(URLRequest(url: url))
  }

  /// Over the screen in front, in a navigation bar that holds the way out.
  func present(over parent: UIViewController) {
    let holder = UINavigationController(rootViewController: self)
    holder.presentationController?.delegate = self
    parent.present(holder, animated: true)
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    guard webView.url?.absoluteString.hasPrefix(site) == true,
      let host = URL(string: site)?.host
    else { return }
    webView.configuration.websiteDataStore.httpCookieStore.getAllCookies { [weak self] all in
      let ours = all.filter { cookie in
        let domain = cookie.domain.hasPrefix(".") ? String(cookie.domain.dropFirst()) : cookie.domain
        return host == domain || host.hasSuffix("." + domain)
      }
      guard ours.contains(where: { $0.name == "SAPISID" }) else { return }
      self?.finish(ours.map { "\($0.name)=\($0.value)" }.joined(separator: "; "))
      self?.dismiss(animated: true)
    }
  }

  @objc private func cancel() {
    finish(nil)
    dismiss(animated: true)
  }

  /// Swiped down.
  func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
    finish(nil)
  }

  private func finish(_ cookies: String?) {
    done?(cookies)
    done = nil
  }
}
