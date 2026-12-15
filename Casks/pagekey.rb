cask "pagekey" do
  version "0.1.0"
  sha256 "3ac1d11ac08311311d2978e5449eee39682fdf1b660ed6bf9a3a3b5978eb0927"

  url "https://github.com/no-vici/pagekey/releases/download/v#{version}/pagekey-v#{version}-macos-universal.dmg"
  name "pagekey"
  desc "Minimalist, zero-bloat Rust PDF page & metadata CLI tool"
  homepage "https://github.com/no-vici/pagekey"

  binary "pagekey/pagekey"
end
