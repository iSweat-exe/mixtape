import UIKit
import WebKit

/// Runs a foreign script, the body of a function of one argument `input`, in a web view that
/// is not seen, without network, and gone afterwards. The page has a process of its own: the
/// interface stays free.
///
/// To be used on the main thread, where `done` is called: with the text, or with nil and what
/// went wrong.
final class ScriptPage: NSObject, WKNavigationDelegate {
  private static let limit: TimeInterval = 45
  private static let page = """
    <!doctype html><meta http-equiv="Content-Security-Policy" \
    content="default-src 'none'; script-src 'unsafe-eval'">
    """

  private let web: WKWebView
  private let script: String
  private let input: String
  private var done: ((String?, String?) -> Void)?
  private var opened = false
  /// Nobody else holds the page while it works.
  private var itself: ScriptPage?

  init(script: String, input: String, done: @escaping (String?, String?) -> Void) {
    self.script = script
    self.input = input
    self.done = done
    let configuration = WKWebViewConfiguration()
    configuration.websiteDataStore = .nonPersistent()
    web = WKWebView(frame: CGRect(x: 0, y: 0, width: 1, height: 1), configuration: configuration)
    super.init()
  }

  /// `parent`: iOS slows down a page that is in no window.
  func start(in parent: UIView?) {
    itself = self
    web.navigationDelegate = self
    web.isUserInteractionEnabled = false
    web.accessibilityElementsHidden = true
    web.alpha = 0.01
    parent?.insertSubview(web, at: 0)
    DispatchQueue.main.asyncAfter(deadline: .now() + Self.limit) { [weak self] in
      self?.finish(nil, "the script took too long")
    }
    web.loadHTMLString(Self.page, baseURL: nil)
  }

  func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
    guard !opened else { return }
    opened = true
    web.callAsyncJavaScript(script, arguments: ["input": input], in: nil, in: .page) {
      [weak self] result in
      switch result {
      case .success(let value):
        let text = value as? String
        self?.finish(text, text == nil ? "the script returned no text" : nil)
      case .failure(let error):
        let told = (error as NSError).userInfo["WKJavaScriptExceptionMessage"] as? String
        self?.finish(nil, told ?? error.localizedDescription)
      }
    }
  }

  /// The page stays where it is.
  func webView(
    _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
    decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
  ) {
    decisionHandler(opened ? .cancel : .allow)
  }

  func webView(
    _ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error
  ) {
    finish(nil, error.localizedDescription)
  }

  func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
    finish(nil, "the script was stopped by the system")
  }

  private func finish(_ text: String?, _ error: String?) {
    guard let done = done else { return }
    self.done = nil
    web.navigationDelegate = nil
    web.removeFromSuperview()
    done(text, error)
    itself = nil
  }
}
