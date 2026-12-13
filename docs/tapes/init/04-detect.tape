# Render: vhs docs/tapes/init/04-detect.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 04-detect.gif beside this file.
Output docs/tapes/init/04-detect.gif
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
Type `printf '{"dependencies":{"next":"14","stripe":"14"}}' > package.json && clear`
Enter
Show
Type "cat package.json"
Enter
Sleep 1s
Type "evnx init"
Enter
Sleep 2.5s
Type "y"
Enter
Sleep 3s
