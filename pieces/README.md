# Pieces

Small, whole pieces of a mod, written in UW and meant to be read. In the folder of a mod made with `uw new`:

```
uw add                                   # what comes with UW
uw add bank                              # copies pieces/bank into your mod
uw add ../my_other_mod/taverns           # any folder of .uw files
uw add https://github.com/you/repo#inn   # a folder of a git repository
uw test                                  # plays the tests the pieces bring
```

| Piece | What it adds | What it shows |
|---|---|---|
| [bank](bank/bank.uw) | savings in every town, with interest | a field of your own on every town (`record`), a menu, `every 7 days` |
| [trainer](trainer/trainer.uw) | lessons in riding and power strike | a function that works out a price, `inc(Player.riding)` |
| [caravan](caravan/caravan.uw) | a caravan of your own that trades between the towns | a party on the map: its template, where it rides, what it says |
| [challenge](challenge/challenge.uw) | fights in the arena for a growing purse | a `mission` of your own: `spawn`, `on win do`, the menu after it |
| [companion](companion/companion.uw) | a companion of your own with a wish of her own | a new hero, a talk that comes back to its questions, a small `quest` |
| [courier](courier/courier.uw) | letters to carry between towns, against the clock | a `quest` with `days`, `reward` and `on fail do`, variables of the whole mod (`var`), `relation(...)` |
| [ferry](ferry/ferry.uw) | ships between towns by the sea | a list (`const ports = [...]`), `in`, a procedure with a town as its value |
| [guildjob](guildjob/guildjob.uw) | work for the merchants' guild, better paid the more it trusts you | a `quest` from start to end: giver, days, reward, notes, giving up |
| [hunt](hunt/hunt.uw) | hunting from the camp, once a day | a table of your own (`card Prey(what, meat);`), `Prey[n].what`, `Random(100)` |
| [inn](inn/inn.uw) | an inn in every town: rumours, men to hire, a bed | a talk with `if` in it, a function that answers with a text |
| [investor](investor/investor.uw) | shares in the shops of every town, on a screen of their own | `screen`: a list that scrolls, links, a check box |
| [ledger](ledger/ledger.uw) | the towns of Calradia, the richest first, and who holds them | `screen`: pages with tabs, columns, panels, sorted lists with headings, words to write, a slider |
| [smith](smith/smith.uw) | a smith who forges you a sword while the days go by | an item of your own (`item … like …`), a variable that begins with `none`, `every 24 hours when` |
| [workshop](workshop/workshop.uw) | a workshop in any town that earns by the week and can grow | a kind of your own (`type`), fields on every town, work done by the week |
| [rumours](rumours/rumours.uw) | a tavern keeper who sells rumours of where the lords are | adding to one of the game's own talks, a variable a talk remembers, one of a list at random |
| [spy](spy/spy.uw) | a spy who names the weakest lord of each kingdom | a function that looks through a list for the best one |

A piece is copied, so it is yours: read it, change it, move the folder where you like. Adding it again from the same
place brings the new version, unless you changed a line; then nothing is written. A piece that makes something your mod
already has under that name is refused before a file is written.

**Making one:** a folder of `.uw` files, a first line `// what it is`, and a `.play` file that tries it. Extend the game
(`extend menu Town;`) instead of changing its files, and keep what it stores in fields of its own.
