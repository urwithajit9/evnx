# Render: vhs docs/tapes/init/07-monorepo.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 07-monorepo.gif beside this file.
Output docs/tapes/init/07-monorepo.gif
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
Type "evnx init --yes -q && mkdir -p apps/web && clear"
Enter
Show
Type "evnx init --with nextjs --yes --dir apps/web"
Enter
Sleep 3.5s
Type "evnx validate"
Enter
Sleep 2.5s
