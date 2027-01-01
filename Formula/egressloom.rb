class Egressloom < Formula
  desc "Inspect synthetic AI requests locally and review masking results"
  homepage "https://github.com/alirahimi818/egressloom"
  url "https://github.com/alirahimi818/egressloom/archive/4a28f57e39ecb0bd79dc15a2b9979d3752965dda.tar.gz"
  version "0.1.0-beta.2"
  sha256 "d50f0dd50b9f082230ce99cedffe337702a840e19267fcb667bb89fa200d5198"
  license "MIT"

  env :std

  depends_on "rust" => :build
  depends_on :macos

  def install
    ENV["CARGO_TARGET_DIR"] = buildpath/"target"
    system "cargo", "build", "--release", "--locked", "--features", "routes", "--bin", "egressloom"
    system "sh", "packaging/native.sh", "app"
    libexec.install "target/EgressLoom.app"
    bin.install_symlink libexec/"EgressLoom.app/Contents/MacOS/egressloom-cli" => "egressloom"
  end

  def caveats
    <<~EOS
      Open the local panel with:
        open "#{opt_libexec}/EgressLoom.app"
      This beta does not protect live traffic.
    EOS
  end

  test do
    system bin/"egressloom", "self-test"
    assert_match version.to_s, shell_output("#{bin}/egressloom --version")
    app = libexec/"EgressLoom.app"
    assert_path_exists app/"Contents/Resources/panel/results.js"
    system "/usr/bin/codesign", "--verify", "--deep", "--strict", app
  end
end
