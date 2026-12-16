# AnsCalc

AnsCalc is a keyboard-first scientific calculator for Linux, built with Rust and Slint. It runs offline and shows exact and decimal results together.

## Editing a fraction

Typing `/` opens a fraction and places the cursor in the denominator. Press **Space** to step outside it.

| Keys before Enter | Expression | Result |
| --- | --- | --- |
| `12/3+4` | 12 ÷ (3 + 4) | 12/7 |
| `12/3` **Space** `+4` | (12 ÷ 3) + 4 | 8 |

## Workspaces

Use **Alt+1** through **Alt+8** to switch between standard calculations, complex numbers, statistics, number bases, equations, matrices, tables and vectors. Each workspace keeps its unfinished work during the session.

**Ctrl+K** searches calculator actions. **Ctrl+H** opens history. Saving history between sessions is opt-in.

## Release status

The first Linux release is in testing. This repository currently contains the project overview. The source code and AppImage have not been published yet.
