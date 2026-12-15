class Breadcrumb < Formula
  desc "Local Git breadcrumbs for picking up interrupted work"
  homepage "https://github.com/poorvajasathasivam/crumb"
  url "https://github.com/poorvajasathasivam/crumb.git",
      tag: "v0.1.0"
  license "MIT"

  depends_on "rust" => :build
  depends_on "git"

  def fetch
    system "cargo", "fetch", *std_cargo_fetch_args
  end

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "crumb #{version}", shell_output("#{bin}/crumb --version")
  end
end
