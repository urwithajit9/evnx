# Render: vhs docs/tapes/init/01-blank.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 01-blank.gif beside this file.
Output docs/tapes/init/01-blank.gif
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
Sleep 600ms
Enter
Sleep 1.5s
# Blank is preselected, and writes without a second question
Enter
Sleep 2.5s
Type "ls -A && cat .gitignore"
Enter
Sleep 3s
