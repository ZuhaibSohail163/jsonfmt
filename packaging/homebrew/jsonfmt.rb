# Homebrew formula for the headless CLI (Task 1049).
# Lives in the tap repository ZuhaibSohail163/homebrew-jsonfmt as Formula/jsonfmt.rb.
# Rendered by scripts/render-packaging.sh; placeholders: @VERSION@ and @SHA_*@.
class Jsonfmt < Formula
  desc "Format, minify, validate and convert JSON (headless CLI)"
  homepage "https://github.com/ZuhaibSohail163/jsonfmt"
  version "@VERSION@"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v@VERSION@/jsonfmt-cli-@VERSION@-aarch64-apple-darwin.tar.gz"
      sha256 "@SHA_CLI_AARCH64_APPLE_DARWIN@"
    end
    on_intel do
      url "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v@VERSION@/jsonfmt-cli-@VERSION@-x86_64-apple-darwin.tar.gz"
      sha256 "@SHA_CLI_X86_64_APPLE_DARWIN@"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v@VERSION@/jsonfmt-cli-@VERSION@-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "@SHA_CLI_X86_64_UNKNOWN_LINUX_GNU@"
    end
  end

  def install
    bin.install "jsonfmt"
    doc.install "README.md", "CLI.md", "THIRD-PARTY-NOTICES.html"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/jsonfmt --version")
    assert_equal "{\"a\":1}\n", pipe_output("#{bin}/jsonfmt minify", "{ \"a\" : 1 }")
    pipe_output("#{bin}/jsonfmt validate -q", "{", 1)
  end
end
