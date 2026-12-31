Output demo.mp4
Output demo.gif
Set Shell "bash"
Set FontSize 32
Set Width 1800
Set Height 1210
Set Padding 42
Set LineHeight 1.25
Set Framerate 30
Set TypingSpeed 45ms
Set CursorBlink false
Set Theme { "name": "Mochila", "black": "#2B1D14", "red": "#E07A5F", "green": "#A3B56B", "yellow": "#E8B25E", "blue": "#D58A4E", "magenta": "#D9A0B0", "cyan": "#9DBFAF", "white": "#F6E9D6", "brightBlack": "#8C7461", "brightRed": "#E07A5F", "brightGreen": "#A3B56B", "brightYellow": "#E8B25E", "brightBlue": "#D58A4E", "brightMagenta": "#D9A0B0", "brightCyan": "#9DBFAF", "brightWhite": "#FFF8EC", "background": "#1F140D", "foreground": "#F6E9D6", "selection": "#5A3A24", "cursor": "#D58A4E" }
Hide
Type "exec bash start.sh"
Enter
Sleep 1s
Show
Sleep 600ms
Type "mochila import ~/.claude --out my-setup"
Sleep 300ms
Enter
Sleep 2s
Type "mochila apply my-setup"
Sleep 300ms
Enter
Sleep 4s
Type "cat ~/.codex/config.toml"
Sleep 300ms
Enter
Sleep 3500ms
