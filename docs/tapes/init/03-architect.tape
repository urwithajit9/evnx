# Render: vhs docs/tapes/init/03-architect.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 03-architect.gif beside this file.
Output docs/tapes/init/03-architect.gif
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
Sleep 1.2s
Down
Down
Sleep 400ms
Enter
Sleep 1.2s
# Esc goes back to the menu
Escape
Sleep 1.2s
Down
Down
Enter
Sleep 1s
Enter
Sleep 1s
Enter
Sleep 1s
Type "stripe"
Sleep 600ms
Enter
Sleep 1.2s
Space
Sleep 400ms
Enter
Sleep 1s
Enter
Sleep 2s
Type "y"
Enter
Sleep 3s
