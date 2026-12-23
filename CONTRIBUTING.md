# Taking part

**Something does not work, or a message did not help you?** Open an issue with the smallest `.uw` file that shows it.
A message that left you stuck counts as a mistake of ours.

**A piece for others to use?** See [pieces/README.md](pieces/README.md): one `.uw` file and a `.play` file that tries it.

**A change to the compiler?**

1. Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). UW is a language, not a set of ready-made features: no word for a
   single mechanic (sprinting, stealth) goes into the compiler, those are written in UW.
2. `cargo test --workspace`. Tests that need the game's Module System skip themselves when it is not there.
3. Add a test that fails without your change, and a line in `CHANGELOG.md` if a modder will notice it.
4. Open a pull request. It is merged when every check is green.

Commit messages are in English. Names of the game's own things are taken from the Module System, never guessed.
**Never add files of the game or of the Module System**, and nobody else's mod without their word.

What you send is published under the repository's [LICENSE](LICENSE).
