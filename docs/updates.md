# Update Nark, or remove it

On the Mac. For Linux see [its own page](linux.md).

Nark does not look for a new version, so it cannot tell you of one, even if it mends a hole: update it now and then.

In the Terminal, go to the folder you cloned (`cd nark`, if it lies in your home folder). Then `git pull`, and
`scripts/setup.sh`. It changes nothing while Nark is up over the screen or a letter is on its way. Nark keeps
the one version before, as `version-before` in `~/Library/Application Support/Nark`. If you put it elsewhere with
`NARK_INTO`, write that before `scripts/setup.sh` each time.

## Go back to the version before

In the folder you cloned:

```sh
rm -rf target/Nark.ready
ditto ~/Library/Application\ Support/Nark/version-before target/Nark.ready && scripts/install.sh
```

The version you did not like is then the one before, so the same two lines bring it back.

## Why macOS asks again

You sign Nark on your own Mac, without an Apple account. macOS then takes each build for a new app,
so after each update you take the last three steps of the install again: "Let macOS ask", the switch in
System Settings, and "Quit and open again". To be spared that, make a certificate of your own:

```sh
scripts/cert.sh
```

It is good on this Mac only and lies in your login keychain. macOS asks for your password twice:
once to trust it for signing code, and once when `codesign` wants to use the key. Each update is then
signed with the certificate of the Nark that is installed.

**There, pick Allow**, and again at each build. "Always Allow" is easier and has a price: any program
that runs as you could then sign itself as Nark without asking you, and see your screen with the
permission you gave Nark.

## It is switched on, and Nark says it is not

Then the switch in System Settings is for an older build. Quit Nark, run this, and open it again:

```sh
tccutil reset ScreenCapture studio.smitner.nark
```

## Remove it

Quit it from the menu bar, take it out of your login items if you put it there, then:

```sh
tccutil reset ScreenCapture studio.smitner.nark
rm -rf /Applications/Nark.app ~/Library/Application\ Support/Nark ~/Library/Logs/Nark.log
```

If you made the certificate, this takes it out of your keychain, with its key and the trust you gave it:

```sh
security delete-identity -t -c "Nark Local Signing"
```

If you put Nark elsewhere with `NARK_INTO`, take `Nark.app` and `version-before` out of that folder as well.

What is left is the folder you cloned, and in your home folder what was made for an agent, **with the pictures
you told it**: `for-claude`, if you connected Claude Code with the one line; in our other examples your script,
`for-robin` and `claude-answers.txt`.
