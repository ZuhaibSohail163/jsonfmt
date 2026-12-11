# Homebrew cask for the desktop app (Task 1049).
# Lives in the tap repository ZuhaibSohail163/homebrew-jsonfmt as Casks/jsonfmt-gui.rb.
# The app bundle also contains the CLI; the cask links both commands, so
# `brew install --cask jsonfmt-gui` gives the GUI plus `jsonfmt` on PATH.
# CLI-only users (and Linux) install the `jsonfmt` formula instead.
cask "jsonfmt-gui" do
  arch arm: "arm64", intel: "x64"

  version "@VERSION@"
  sha256 arm:   "@SHA_GUI_AARCH64_APPLE_DARWIN@",
         intel: "@SHA_GUI_X86_64_APPLE_DARWIN@"

  url "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v#{version}/jsonfmt-#{version}-osx-#{arch}.dmg"
  name "SyntaxDesk"
  name "JSON Formatter" # the name of releases up to v0.2.x
  desc "Format, minify, validate and convert JSON (desktop app + CLI)"
  homepage "https://github.com/ZuhaibSohail163/jsonfmt"

  depends_on macos: ">= :big_sur"
  conflicts_with formula: "jsonfmt"

  app "SyntaxDesk.app"
  binary "#{appdir}/SyntaxDesk.app/Contents/MacOS/jsonfmt"
  binary "#{appdir}/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui"

  # Only `brew uninstall --zap` removes the preferences (docs/PRIVACY.md); a normal uninstall keeps them.
  zap trash: "~/Library/Application Support/SyntaxDesk"
end
