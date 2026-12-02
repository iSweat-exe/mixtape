# Installer texts. The reference language: it defines every key.
# Every language file must define the same keys with the same { $variables }
# (checked by the tests of the mixtape-installer crate).

language-name = English
language-label = Language

window-title-install = mixtape setup
window-title-uninstall = mixtape uninstall
window-minimize = Minimize
window-close = Close

rail-label = Steps
rail-install-0 = Welcome
rail-install-1 = Options
rail-install-2 = Installation
rail-install-3 = Done
rail-uninstall-0 = Confirmation
rail-uninstall-1 = Uninstalling
rail-uninstall-2 = Done

sidebar-signed = Signed and verified
sidebar-unsigned = Development build, unsigned

channel-dev = dev
channel-alpha = alpha
channel-beta = beta
channel-rc = release candidate

welcome-title = Install mixtape
welcome-title-update = Update mixtape
welcome-title-reinstall = Reinstall mixtape
welcome-title-downgrade = Install an earlier version
welcome-body = The player for Spotify, YouTube Music and SoundCloud, with playlists shared among friends. No mixtape account to create.
welcome-body-update = Version { $from } is installed and will be replaced by { $to }. Your settings and playlists are kept.
welcome-body-reinstall = Version { $version } is already installed. Its files will be replaced; your data is kept.
welcome-body-downgrade = Version { $from } is installed, but this installer carries the earlier version { $to }. Your data is kept, though an earlier version may not read what a newer one wrote.
stat-size = Size
stat-duration = Duration
stat-duration-value = Under a minute
stat-updates = Updates
stat-updates-value = Automatic
welcome-folder = Folder:
welcome-shortcuts = Shortcuts on the desktop and in the Start menu
accept-before = I accept the
accept-link = project license
accept-after = .

btn-customize = Customize
btn-cancel = Cancel
btn-install = Install
btn-update = Update
btn-reinstall = Reinstall
btn-downgrade = Install anyway
btn-back = Back
btn-finish = Finish
btn-retry = Try again
btn-change-folder = Change folder
btn-copy-report = Copy report
btn-copied = Report copied
btn-uninstall = Uninstall
btn-browse = Browse…

options-title = Installation options
options-folder = Installation folder
options-space = { $size } required · { $free } free on { $volume }
options-space-unknown = { $size } required
folder-issue-empty = Enter a folder.
folder-issue-not-absolute = The path must be complete, for example C:\Users\you\mixtape.
folder-issue-root = Choose a folder, not the root of a disk.
folder-issue-invalid-chars = This path contains characters Windows does not allow.
folder-issue-unnormalized = The path must not contain "." or "..".
folder-issue-is-file = A file already has this name.
options-system = System integration
opt-desktop = Desktop shortcut
opt-start = Start menu shortcut
opt-boot = Launch when Windows starts
opt-boot-hint = to stay reachable by your friends
opt-protocol = Open mixtape:// links
opt-protocol-hint = playlist invitations
options-services = Included services
svc-spotify-hint = Playback with Premium. Unofficial module.
svc-ytmusic-hint = Search without an account.
svc-soundcloud-hint = Public listening, no account.

progress-title-install = Installing
progress-title-uninstall = Uninstalling
progress-subtitle = You can keep using your computer.
time-almost = almost done
time-seconds = about { $n } s
time-minutes = about { $n } min
details-show = Show details
details-hide = Hide details
task-install-0 = Verifying the signature
task-install-1 = Copying files
task-install-2 = Creating shortcuts
task-install-3 = Registering mixtape:// links
task-install-4 = Cleaning up
task-uninstall-0 = Checking mixtape
task-uninstall-1 = Removing shortcuts
task-uninstall-2 = Removing files
task-uninstall-3 = Cleaning the registry

done-title-install = mixtape is installed
done-title-update = mixtape is up to date
done-body = On first launch, you will choose your services and your language. Your friends' invitation links will open mixtape directly.
done-launch = Launch mixtape now
done-title-uninstall = mixtape is uninstalled
done-body-uninstall = The application and its shortcuts have been removed. Your shared playlists stay with your friends.
done-body-uninstall-kept = The application and its shortcuts have been removed. Your data stays on this device.

error-title-install = The installation could not be completed
error-title-uninstall = The uninstallation could not be completed
error-code = code { $code }
error-message-access-denied = The chosen folder is write-protected. Nothing was changed on your computer.
error-message-in-use = A file is in use by mixtape. Close it, then try again. Nothing was changed on your computer.
error-message-disk-full = There is not enough space on the disk. Nothing was changed on your computer.
error-message-signature = The installer file was altered or is not signed. Download it again from the official site.
error-message-payload = The installer file is unreadable or corrupted. Download it again.
error-message-registry = Registering mixtape with Windows failed. Nothing was changed on your computer.
error-message-not-installed = No mixtape installation was found here. Nothing was removed.
error-message-bad-folder = The chosen folder cannot be created. Choose another one. Nothing was changed on your computer.
error-message-other = An unexpected error interrupted the operation. Nothing was changed on your computer.
error-detail-access-denied = Access denied: { $path }
error-detail-in-use = File in use: { $path }
error-detail-disk-full = Not enough space: { $path }
error-detail-signature = Invalid signature: { $path }
error-detail-payload = Unreadable package: { $path }
error-detail-registry = Registry write failed: { $path }
error-detail-not-installed = Not an installation: { $path }
error-detail-bad-folder = Invalid folder: { $path }
error-detail-other = Error: { $path }

uninstall-title = Uninstall mixtape
uninstall-body = The application and its shortcuts will be removed. Your shared playlists stay with your friends.
keep-title = Keep my data on this device
keep-body = Playlists, themes and device key. A reinstall will find them again.
keep-warning = Your local playlists will be lost. This device's key will be removed from your shared playlists.

unit-kb = KB
unit-mb = MB
unit-gb = GB
unit-decimal = .
