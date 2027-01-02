class TriClips < Formula
  desc "Finds the good moments in game clips and lets you sort them"
  homepage "https://github.com/glime32/tri-clips"
  url "https://github.com/glime32/tri-clips.git", tag: "v0.2.0"
  license "MIT"

  depends_on "rust" => :build
  depends_on "ffmpeg"
  depends_on "tesseract"

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match "tri-clips", shell_output("#{bin}/tri-clips help")
  end
end
