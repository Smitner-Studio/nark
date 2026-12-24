# Update Nark, or remove it

In the folder you cloned: `git pull`, then `scripts/setup.sh`. It changes nothing while Nark is up
over the screen or a letter is on its way. Nark keeps the one version before, as
`version-before` in `~/Library/Application Support/Nark`.

## Why macOS asks again

You sign Nark on your own Mac, without an Apple account. macOS then takes each build for a new app,
so after each update you take the last three steps of the install again: "Let macOS ask", the switch in
System Settings, and "Quit and open again". To be spared that, make a certificate of your own:

```sh
scripts/cert.sh
```

It is good on this Mac only and lies in your login keychain. macOS asks for your password twice:
once to trust it for signing code, and once when `codesign` wants to use the key.

**There, pick Allow**, and again at each build. "Always Allow" is easier and has a price: any program
that runs as you could then sign itself as Nark without asking you, and see your screen with the
permission you gave Nark.

## It is switched on, and Nark says it is not

Then the switch in System Settings is for an older build. Quit Nark, run this, and open it again:

```sh
tccutil reset ScreenCapture studio.smitner.nark
```

## Remove it

Quit it from the menu bar, then:

```sh
tccutil reset ScreenCapture studio.smitner.nark
rm -rf /Applications/Nark.app ~/Library/Application\ Support/Nark ~/Library/Logs/Nark.log
```

If you made the certificate, this takes it out of your keychain, with its key and the trust you gave it:

```sh
security delete-identity -t -c "Nark Local Signing"
```

What is left is the folder you cloned, and what you made for an agent: your script, and what it wrote, in
our examples `claude-answers.txt` and `for-robin` in your home folder.
