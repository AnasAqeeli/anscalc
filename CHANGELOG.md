# AnsCalc 1.0.0 · Linux x86_64

The first Linux x86_64 build brings editable textbook expressions, exact and decimal results, eight resumable modes and searchable keyboard actions. Press Ctrl+K to find a function, or Alt+1 through Alt+8 to change modes.

The AppImage runs directly. The optional per-user installer checks its inputs and refuses symlinked destinations and modified files. Removing the launcher keeps local preferences and memory.

## Choosing a download

Use `AnsCalc-x86_64.AppImage` for a portable calculator or `AnsCalc-1.0.0-x86_64.tar.gz` for desktop integration. Save `SHA256SUMS` alongside your download, run `sha256sum --check --ignore-missing SHA256SUMS`, and confirm your file is listed as `OK`. The named source archive contains the offline dependencies omitted from GitHub's automatic snapshots.

## Tested scope and limitations

Tested on Arch Linux x86_64 with glibc 2.44, Wayland and X11. Older Linux runtimes and other distributions are unverified. Physical numpad repeat, window dragging, launcher behavior after signing back in and end-to-end screen-reader use still need hands-on testing. The accessibility interface exposes names for all 50 buttons.

Numerical solvers depend on the initial guess. The calculator does not plot graphs.
