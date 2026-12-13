# Render: vhs docs/tapes/init/05-from-source.tape   (https://github.com/charmbracelet/vhs)
# Needs evnx 0.16.2 or later on PATH. Writes 05-from-source.gif beside this file.
Output docs/tapes/init/05-from-source.gif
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
Type `mkdir src && printf 'const a = process.env.DATABASE_URL;\nconst k = process.env[name];\n' > src/app.js && clear`
Enter
Show
Type "cat src/app.js"
Enter
Sleep 1s
Type "evnx init --from-source --yes"
Enter
Sleep 3.5s
Type "cat .env.example"
Enter
Sleep 3s
