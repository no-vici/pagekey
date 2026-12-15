cask "pagekey" do
  version "0.1.0"
  sha256 :no_check

  url "https://github.com/no-vici/pagekey/releases/download/v#{version}/pagekey-v#{version}-macos-universal.dmg"
  name "pagekey"
  desc "Minimalist, zero-bloat Rust PDF page & metadata CLI tool"
  homepage "https://github.com/no-vici/pagekey"

  binary "pagekey/pagekey"
end
