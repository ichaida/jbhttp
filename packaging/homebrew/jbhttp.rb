# Homebrew Formula for jbhttp (source-build fallback; prebuilt release formulas
# are generated automatically by packaging/homebrew/generate-formula.sh).
class Jbhttp < Formula
  desc "JetBrains HTTP Client in Rust — reusable library, CLI runner, and Ratatui TUI"
  homepage "https://github.com/ichaida/jbhttp"
  url "https://github.com/ichaida/jbhttp/archive/refs/heads/main.tar.gz"
  version "0.1.0"
  license "MIT"
  head "https://github.com/ichaida/jbhttp.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    (testpath/"sample.http").write <<~HTTP
      ### Sample Request
      # @name health
      GET https://example.com/health
      Accept: application/json
    HTTP

    output = shell_output("#{bin}/jbhttp list #{testpath}/sample.http")
    assert_match "health", output
    assert_match "https://example.com/health", output
  end
end
