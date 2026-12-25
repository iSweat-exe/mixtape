import AVFoundation
import MediaPlayer
import Tauri
import UIKit
import WebKit

struct RegisterArgs: Decodable {
  let channel: Channel
}

struct SignInArgs: Decodable {
  let url: String
  let site: String
}

struct RunScriptArgs: Decodable {
  let script: String
  let input: String
}

private struct ScriptAnswer: Encodable {
  let text: String
}

private struct SignedIn: Encodable {
  let cookies: String?
}

struct NowPlayingArgs: Decodable {
  let title: String
  let artist: String
  let artwork: String?
  let playing: Bool
  let positionMs: Double
  let durationMs: Double?
}

private struct Message: Encodable {
  let action: String
  let positionMs: Int?
}

/// The audio session that lets the sound go on behind the lock screen, and the system's
/// "now playing" controls.
class MediaPlugin: Plugin {
  private var channel: Channel?
  private var artworkUrl: String?
  private var artwork: MPMediaItemArtwork?

  private func send(_ action: String, _ positionMs: Int? = nil) {
    try? channel?.send(Message(action: action, positionMs: positionMs))
  }

  @objc public func register(_ invoke: Invoke) throws {
    channel = try invoke.parseArgs(RegisterArgs.self).channel
    // "playback": heard with the silent switch on, and in the background.
    try AVAudioSession.sharedInstance().setCategory(.playback, mode: .default)

    DispatchQueue.main.async {
      let commands = MPRemoteCommandCenter.shared()
      self.on(commands.playCommand, "play")
      self.on(commands.pauseCommand, "pause")
      self.on(commands.togglePlayPauseCommand, "toggle")
      self.on(commands.nextTrackCommand, "next")
      self.on(commands.previousTrackCommand, "previous")
      commands.changePlaybackPositionCommand.addTarget { [weak self] event in
        guard let event = event as? MPChangePlaybackPositionCommandEvent else {
          return .commandFailed
        }
        self?.send("seek", Int(event.positionTime * 1000))
        return .success
      }
    }

    let center = NotificationCenter.default
    // A call or an alarm takes the sound.
    center.addObserver(
      forName: AVAudioSession.interruptionNotification, object: nil, queue: .main
    ) { [weak self] note in
      let raw = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
      if raw == AVAudioSession.InterruptionType.began.rawValue { self?.send("pause") }
    }
    // Headphones pulled out: the music must not come out of the speaker.
    center.addObserver(
      forName: AVAudioSession.routeChangeNotification, object: nil, queue: .main
    ) { [weak self] note in
      let raw = note.userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt
      if raw == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue {
        self?.send("pause")
      }
    }
    invoke.resolve()
  }

  private func on(_ command: MPRemoteCommand, _ action: String) {
    command.addTarget { [weak self] _ in
      self?.send(action)
      return .success
    }
  }

  @objc public func signIn(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SignInArgs.self)
    guard let url = URL(string: args.url) else {
      invoke.reject("not an address")
      return
    }
    DispatchQueue.main.async {
      guard let front = self.manager.viewController else {
        invoke.reject("no screen to show the page on")
        return
      }
      SignInScreen(url: url, site: args.site) { cookies in
        invoke.resolve(SignedIn(cookies: cookies))
      }.present(over: front)
    }
  }

  @objc public func runScript(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(RunScriptArgs.self)
    DispatchQueue.main.async {
      ScriptPage(script: args.script, input: args.input) { text, error in
        if let text = text {
          invoke.resolve(ScriptAnswer(text: text))
        } else {
          invoke.reject(error ?? "the script failed")
        }
      }.start(in: self.manager.viewController?.view)
    }
  }

  @objc public func update(_ invoke: Invoke) throws {
    let now = try invoke.parseArgs(NowPlayingArgs.self)
    if now.playing {
      try AVAudioSession.sharedInstance().setActive(true)
    }
    DispatchQueue.main.async {
      self.load(now.artwork)
      var info: [String: Any] = [
        MPMediaItemPropertyTitle: now.title,
        MPMediaItemPropertyArtist: now.artist,
        MPNowPlayingInfoPropertyElapsedPlaybackTime: now.positionMs / 1000,
        MPNowPlayingInfoPropertyPlaybackRate: now.playing ? 1.0 : 0.0,
      ]
      if let duration = now.durationMs {
        info[MPMediaItemPropertyPlaybackDuration] = duration / 1000
      }
      if let artwork = self.artwork {
        info[MPMediaItemPropertyArtwork] = artwork
      }
      MPNowPlayingInfoCenter.default().nowPlayingInfo = info
    }
    invoke.resolve()
  }

  @objc public func clear(_ invoke: Invoke) {
    DispatchQueue.main.async {
      MPNowPlayingInfoCenter.default().nowPlayingInfo = nil
    }
    try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    invoke.resolve()
  }

  private func load(_ address: String?) {
    if address == artworkUrl { return }
    artworkUrl = address
    artwork = nil
    guard let address = address, address.hasPrefix("https://"), let url = URL(string: address)
    else { return }
    URLSession.shared.dataTask(with: url) { [weak self] data, _, _ in
      guard let data = data, let image = UIImage(data: data) else { return }
      DispatchQueue.main.async {
        guard let self = self, self.artworkUrl == address else { return }
        let artwork = MPMediaItemArtwork(boundsSize: image.size) { _ in image }
        self.artwork = artwork
        MPNowPlayingInfoCenter.default().nowPlayingInfo?[MPMediaItemPropertyArtwork] = artwork
      }
    }.resume()
  }
}

@_cdecl("init_plugin_media_controls")
func initPlugin() -> Plugin {
  return MediaPlugin()
}
