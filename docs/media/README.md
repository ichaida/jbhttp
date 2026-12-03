# Screenshots & Demo Media Guide

Drop captured screenshots and demo recordings into this directory (`docs/media/`) using these filenames to showcase `jbhttp` cleanly in `README.md`:

| Filename | Recommended Size | What to Capture |
| --- | --- | --- |
| `desktop-dark.png` | `2880×1800` (2x Retina) | Full Desktop IDE (Dark theme) with `examples/demo.http` open, green ▶ gutter buttons visible, and a 200 OK JSON response + passed tests in **Services** |
| `desktop-light.png` | `2880×1800` (2x Retina) | Desktop IDE in JetBrains Light theme showing `{{variable}}` hover tooltip or `⌘K` Command Palette |
| `tui.png` | `1600×1000` | Ratatui TUI running `jbhttp tui examples/demo.http --env dev` with response body & Tests tab |
| `demo.gif` (or `demo.mp4`) | `1440×900`, 20–40s | Quick flow: edit a `.http` request → autocomplete `{{` → click green ▶ gutter icon → response + `client.test` passes in Services |

Once added, embed them directly near the top of `README.md`:

```markdown
![jbhttp Desktop IDE](docs/media/desktop-dark.png)
```
