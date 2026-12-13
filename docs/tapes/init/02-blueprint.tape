# Render: vhs docs/tapes/init/02-blueprint.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 02-blueprint.gif beside this file.
Output docs/tapes/init/02-blueprint.gif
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
Type "evnx init --list-blueprints"
Enter
Sleep 3s
Type "clear && evnx init --blueprint t3_modern --dry-run"
Enter
Sleep 3s
Type "clear && evnx init"
Enter
Sleep 1.2s
Down
Sleep 400ms
Enter
Sleep 1.5s
Enter
Sleep 2.5s
Type "y"
Enter
Sleep 3s
