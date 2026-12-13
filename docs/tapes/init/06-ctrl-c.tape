# Render: vhs docs/tapes/init/06-ctrl-c.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 06-ctrl-c.gif beside this file.
Output docs/tapes/init/06-ctrl-c.gif
Set Shell "bash"
Set FontSize 18
Set Width 1100
Set Height 650
Set TypingSpeed 45ms
Set Theme "Catppuccin Mocha"
Env CI ""

Hide
Type "cd $(mktemp -d) && git init -q && clear"
Enter
Show
Type "evnx init"
Enter
Sleep 1.5s
Ctrl+C
Sleep 1.2s
Type "echo exit=$? && ls -A"
Enter
Sleep 2.5s
