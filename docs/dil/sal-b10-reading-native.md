# SAL-B10 (F12) — "Reading Native" (`uw view`): merged text + lane record

> Durum: **işlendi (2026-12-10, lane INT-C).** SAL-B01…B09 + H1 entegre ve
> `Viewer`'a bağlı; aşağıdaki **A** metni `docs/dil/CORE-v0.md` §8, **B** metni
> `docs/kilavuz/UW_KILAVUZU.md` §3.6, **C** metni `docs/guide.md` §3.7 olarak
> bire bir işlendi; §4 `uw view` satırları da güncellendi. Bu dosya artık
> taslak değil, şerit kaydıdır (HARITA satırı "işlenince güncelle" diyordu;
> yol değişmedi, yalnız içerik güncellendi — `docs_map` etkilenmez).
>
> Kanıt (yerel, bu şeritte koşuldu): `target/debug/uw.exe view --help` →
> `error: uw view: unknown argument '--help'` (exit 1; yani `--help` hâlâ yok).
> `target/debug/uw.exe view` ölçüsü: **all 41048/85308 (48.1%)** — dialogs
> 4517/11141 (40.5%), items 97/97 (100.0%), menus 4330/8454 (51.2%),
> mission_templates 5530/11779 (46.9%), presentations 6210/11913 (52.1%),
> scene_props 737/1421 (51.9%), scripts 17757/36740 (48.3%),
> simple_triggers 1159/2713 (42.7%), tableau_materials 525/563 (93.3%),
> triggers 186/487 (38.2%). En sık solda kalanlar: `eq` 8568, `try_end` 6732,
> `try_begin` 5162, `else_try` 4794, `ge` 2465, `gt` 1682, `try_for_range` 1360,
> `assign` 1267, `is_between` 945, `troop_slot_eq` 933, `call_script` 773.
> (Ölçü satır-bazlıdır: `try_begin`/`eq` blok görünümünde yazılsa bile "kaldı"
> sayılır — bkz. §A dürüst liste.) `uw coverage` tam çıktısı bu şeritte
> alınmadı; dört rakam buraya yazılmadı.
>
> Kod kanıtı: `crates/uw_core/src/view.rs` (`Viewer::{line,arg,condition,block}`,
> `line_kit_word`, F5 fuse noktası, F7 loop kolu, `Scope` ile F4 `let`),
> `view_f3.rs` (tam karşılaştırma kümesi + `neg is_between`), `view_f4.rs`
> (`assign`/`val_*`/`store_*`), `view_f5.rs` (`call_script` + fuse),
> `view_f6.rs` (slot adları), `view_f7.rs` (döngüler), `view_text.rs`
> (metin kaçışı + konum), `view_h1.rs` (`global.g_x`/`reg` yazımları,
> getter→atama, sondaki isteğe bağlı argümanlar), `crates/uw_cli/src/view.rs`
> (`measure` satır-bazlı, `render_menu`/`render_dialog` bütün-kayıt,
> `verify_blocks`/`verify_atlas`/`verify_txt_folder` + `--verify` kolu),
> testler: `crates/uw_core/tests/view.rs`, `crates/uw_cli/tests/view_dialog.rs`,
> `view_record.rs` (F10), `view_corpus.rs` (F11).

---

## A. CORE-v0 §8 — "Reading Native (`uw view`)" (işlendi)

```markdown
## 8. Reading Native (`uw view`)

`uw view` is read-only: it writes Native down in the core language, one operation
per line (blocks as nested lines), and writes nothing to disk. It is how a modder
reads what the kit does — and its measure is the list of what the language cannot
say yet. It is not `uw roundtrip` (the older Native-shaped text, a separate thing),
not `uw new --from native` / `uw decompile` (an editable project), and not a project
you compile as it stands: lines the language cannot write stay in the kit's own form,
in place, so nothing is hidden.

### Commands

- `uw view [--atlas <atlas.json>] [--top N]` — the measure: per table, how many
  operations the language writes as one line (`written/total`, `N` = most often
  left operations first, default 20). Counting is per line (`Viewer::line`); an
  operation the atlas does not know counts as left under `code <n>`. Because the
  count is per line, structural and condition operations (`try_begin`, `eq`, …)
  count as left even when a block view writes them as `if`/`for` (below) — the
  measure is a debt list, not a block-readability score.
- `uw view dialogs` — every dialog state in kit order with its line count and
  its `dialog.<state>[0..N]` key range.
- `uw view dialog.<state>` / `uw view dialog.<state>[<n>]` — one whole state (or
  one line): a header naming the state and its `dialog.<state>[0..N]` range, then
  every line with its 0-based `dialog.<state>[<n>]` key (preparation lines
  included), its speaker as the atlas holds it, `-> <next>` state, text, and its
  `when:` / `body:` blocks (a consequence that jumps to a menu is noted beside it).
- `uw view menu.<name>` — one whole menu record: flags, text and mesh, the `enter:`
  block with its menu jumps, and every option as `menu.<name>.<option>`, each with
  its `when:` / `body:` blocks and jumps. An option the atlas does not read as a
  list is shown as it is, never dropped.
- `uw view script.<name>` — one script's block.
- `menu.<name>` and `script.<name>` accept a `#<n>` part (from 1) for a repeated
  name; a `#` part that is not a whole number from 1 is an error, never the first
  record. An unknown state, menu, script or out-of-range line index is an error
  naming the valid range / `uw view dialogs`.
- `uw view --verify [--atlas <atlas.json>] [--txt <folder>] [--limit N] [--top N]`
  — corpus check (F11): every written view line is recompiled on its own and every
  fully written block whole, and the lowered operation lists are compared with the
  originals. It prints block/operation counts (written, verified identical,
  mismatched, left), the most often mismatched/left operations, and a bounded set
  of sample mismatches; it exits non-zero when any written line or fully written
  block does not come back identical. It takes no target; `--txt` verifies a
  compiled `.txt` mod folder instead of the atlas blocks, `--limit N` caps the
  block count. Mismatches remain today (the slot writers dominate them — SAL-B09
  K1), so a clean corpus is not claimed.

There is no `uw view --help` (an argument starting with `-` other than
`--atlas`/`--top`/`--verify`/`--txt`/`--limit` is an error).

### How one operation is written

The viewer is the kit vocabulary turned the other way round: it is built from the
same `kit_properties()` words the lowering reads (`run` steps write a call, `set`
steps write an assignment, a one-step `cond` writes a yes/no word). Readings are
tried in order — the kit word, then the `call_script`, slot, text/position,
assignment/arithmetic and remaining-operations families — each earlier reading the
more specific shape (each written line is meant to re-lower to the same operation;
`--verify` is the corpus-wide check of that claim). Examples:

- `(jump_to_scene, "scn_town_6_center", 0)` → `scene.town_6_center.jump(0)`
- `(troop_raise_attribute, "trp_player", ca_strength, 3)` →
  `troop.player.raise_attribute(ca.strength, 3)`
- `(set_jump_mission, "mt_town_center")` → `mission.jump = mission_template.town_center`
- `(change_screen_mission)` → `screen.mission()`
- `(assign, $g_x, 1)` → `global.g_x = 1` (a first local write in a block reads `let`);
  `val_add`/`store_add` → `x += 5` / `x = a + b` (never silently fused to `+=`),
  `val_min`/`store_random_in_range` → `math.min(…)` / `math.random_in_range(…)`
- `(call_script, "script_change_troop_renown", "trp_player", 5)` →
  `script.change_troop_renown(troop.player, 5)`; a following `(assign, :dest, reg0)`
  fuses to `let dest = script.…(…)` only when the kit records that the answer comes
  back in `reg0`/`trigger_result`, otherwise `reg0` stays explicit
- `(troop_set_slot, "trp_player", slot_troop_renown, 500)` → `troop.player.renown = 500`;
  `(troop_get_slot, ":x", "trp_player", slot_troop_occupation)` →
  `let x = troop.player.occupation`
- `(str_store_string, s10, "@…")` → `text.store_string(s10, "…")` with UW escaping
  (`\"`, `\\`, `\n`, `\t`, `\{`, `\}`; the engine's `^` newline marker stays raw);
  `(position_set_x, pos53, 1500)` → `pos53.x = 1500`, a get into a local →
  `let dx = p.x`, moves/rotates/copies read as `p.move_y(0, 250)`-style calls
- getter-only kit words read as one assignment (`(agent_get_team, reg0, :a)` →
  `reg0 = a.team`), and a run word written with trailing optional arguments reads
  with those arguments appended

Arguments: an integer is written as the engine holds it (raw units — the viewer
does no scale conversion, so a bare literal in a scaled local context does not
re-lower identically; that is the open "Native context" scale caveat, and `--verify`
counts it); a text argument `@…` becomes `"…"` through the escaping above; a kit
constant becomes its dotted easy name (`ca_strength` → `ca.strength`), a record
reference becomes `<singular table>.<entry>` lowercased (`p_town_6` → `party.town_6`),
and only when the entry name is `[A-Za-z0-9_]`; a local `:town` becomes `town`.
A Native global (`$g_x` → `global.g_x`) and a register (`reg3`, `s5`, `pos1` — the
kit names stand as written and win over the easy-constant aliases) have written
forms as operands and places; a global or register in the *object* seat of a kit
word (`jump_to_menu $g_x`) still keeps the whole line in kit form.

### Conditions, loops and blocks

`try_begin … else_try … try_end` reads as `if … { … } else if … { … } else { … } }`.
The leading condition operations of a branch become one expression:

- `eq`/`neq`/`lt`/`le`/`gt`/`ge` → `==`/`!=`/`<`/`<=`/`>`/`>=`, with the negated
  sign under `neg` (`neg|lt` → `>=`); `is_between v, lo, hi` (not negated) →
  `v >= lo and v < hi`, negated → `not (v >= lo and v < hi)`.
- A one-step kit condition → its word (`agent.is_alive`, or `word(args)` when the
  word takes arguments); negated → `not <word>`.
- Sequential conditions join with `and`; a condition flagged `this_or_next` joins
  the next one with `or`, and an `or` group inside an `and` is parenthesised.
  A trailing `this_or_next` refuses the whole heading rather than dropping the relation.

`try_for_range` / `try_for_agents` / … read as the language's loop:
`for a in agent where a.is_alive { … }`, `for i in 0..10 { … }` (a range's ×1000
scaling `store_mul` is consumed into the loop variable), with a kind's extra
arguments as the kind call's arguments (`agent(pos, radius)`). A backwards range
has no language form and stays in kit form (its body still reads); so does a loop
head the language cannot write (a register destination, an unwritable bound).

A condition the language cannot write opens `if (kit conditions) {` and each such
operation follows inside as a `// (op, args…)` comment, marked unwritten. A
`try_begin` with no condition does not become an `if` (its body reads in
place); a missing `try_end` ends the view with `} // (no try_end)`.

### What stays in kit form (honest list)

Every line the language cannot write yet is printed exactly as the kit holds it —
e.g. `(neg|eq, :x, 0)` as a statement, an engine-hole text (`{reg3?daughter:son}` —
a closed `{…}` is never guessed into a UW hole, and control characters with no UW
escape stay raw), an unknown/ambiguous/cross-family/dynamic slot, or a
digit-leading slot tail — never dropped, and an operation code the atlas does not
know appears by number (`unknown_op_<code>`). The measure's "most often left" list
is this list, counted per line (above); `--verify`'s mismatched list is the written
lines that do not yet recompile identically. Both are the language's debt list,
not a failure of the view.
```

---

## B. Türkçe kılavuz §3.6 — "Native'i oku" (işlendi)

```markdown
### 3.6. Native'i oku (`uw view`)

Kitin ne yaptığını Module System'e bakmadan okumak için `uw view` vardır.
Bu komut hiçbir şey yazmaz; Native'i çekirdek dilde, satır satır gösterir.
Yazamadığı işlemler kitin kendi biçiminde kalır — hiçbir satır gizlenmez,
atılmaz; o liste dilin "henüz söyleyemedikleri" listesidir.

- `uw view` — ölçü: hangi tabloda işlemlerin yüzde kaçı tek satır yazılabiliyor,
  en sık kit biçiminde kalan işlemler hangileri (`--top N` sayıyı değiştirir,
  `--atlas <dosya>` atlası değiştirir). Ölçü satır satır sayar: `try_begin` ya da
  `eq` gibi işlemler blok görünümünde `if` olarak yazılsa bile ölçüle "kaldı" sayılır.
- `uw view menu.<ad>` — bir menünün tamamı: bayrakları, metni, resmi, giriş bloğu
  ve menü geçişleri, her seçeneği (`menu.<ad>.<seçenek>`) kendi `when:` (koşul) ve
  `body:` (sonuç) bloklarıyla; okunamayan seçenek de olduğu gibi gösterilir.
- `uw view dialog.<durum>` — bir diyalog durumunun bütün satırları; her satırın
  yanında anahtarı vardır: `dialog.<durum>[<sıra>]` (0'dan başlar, hazırlık
  satırları da sayılır). `uw view dialogs` durumları ve satır sayılarını listeler;
  `uw view dialog.<durum>[<sıra>]` tek satırı gösterir.
- `uw view script.<ad>` — bir betiğin bloğu.
- `uw view --verify` — bütün yazılan satırları geri derleyip aynı işleme döndü mü
  diye denetler; uyuşmazlık varsa raporlar ve hata koduyla çıkar (`--limit N` bloğu
  sınırlar, `--txt <klasör>` derlenmiş bir mod klasörünü denetler). Bugün uyuşmazlıklar
  vardır (slot yazımları baskın) — temiz corpus iddia edilmez.

Örnekler (her biri aynı işleme geri derlenebilir):

- `jump_to_scene` → `scene.town_6_center.jump(0)`
- `troop_raise_attribute` → `troop.player.raise_attribute(ca.strength, 3)`
- `(assign, $g_x, 1)` → `global.g_x = 1`; `(val_add, :x, 5)` → `x += 5`
- betik çağrısı → `script.change_troop_renown(troop.player, 5)`, slot →
  `troop.player.renown = 500`, metin işi → `text.store_string(s10, "…")`

Koşullar ve döngüler de okunur olur: `try_begin … else_try … try_end` →
`if … { … } else if … { … } else { … }`; `eq/neq/lt/le/gt/ge` → `==/!=/</<=/>/>=`
(`neg` işaret çevirir), `is_between` aralığa, `this_or_next` → `or`; `try_for_*` →
`for a in agent where … { … }`, aralık → `for i in 0..10 { … }`. Yazılamayan koşul,
satırın üstünde `(kit conditions)` olarak kalır ve ham hâli yorumda gösterilir.

Üç uyarı: (1) Sayılar motorun ham birimleriyle yazılır (ölçek çevrimi görünümde
yapılmaz; çıplak sayıların geri derlemesi bu yüzden her zaman aynı işlem olmayabilir —
`--verify` bunu sayar). (2) `$g_…` globali ve yazmaçlar artık yazılır (`global.g_x`,
`reg3`, `s5`), ama nesne yerindeyken (`jump_to_menu $g_x`) satır kit biçiminde kalır;
motorun `{…}` delikli metinleri de kit biçiminde kalır. (3) `uw view` çıktısı bir proje
dosyası değildir, okuma yardımcısıdır. Kırık hedef (olmayan durum/menü, aralık dışı
satır) hata verir ve geçerli aralığı söyler.
```

---

## C. İngilizce guide §3.7 — "Reading Native" (işlendi)

```markdown
### 3.7 Reading Native

`uw view` reads the kit back in the core language. It writes nothing; a line the
language cannot write yet stays in the kit's own form — `(op, args…)` — in place,
never dropped, so the view is also the list of what is still missing.

- `uw view` — the measure: per table, how many operations become one line, and
  the operations most often left in kit form (`--top N` changes how many,
  `--atlas <file>` picks the atlas). The count is per line: structural and
  condition operations (`try_begin`, `eq`, …) count as left even when a block
  view writes them as `if`/`for`.
- `uw view menu.<name>` — one whole menu record: flags, text, mesh, the enter
  block and its menu jumps, and every option (`menu.<name>.<option>`) with its
  `when:` and `body:` blocks. An option the atlas cannot read as a list is shown
  as it is, never dropped.
- `uw view dialog.<state>` / `dialog.<state>[<n>]` — one whole dialog state (or
  one line), each line with its `dialog.<state>[<n>]` key (0-based, preparation
  lines included), speaker, `-> <next>`, text, `when:` and `body:`.
  `uw view dialogs` lists the states and counts.
- `uw view script.<name>` — one script's block.
- `uw view --verify` — recompiles every written line (and every fully written
  block whole) and compares the operation lists; it reports mismatches and exits
  non-zero on any (`--limit N` caps the blocks, `--txt <folder>` verifies a
  compiled mod folder). Mismatches remain today — slot writers dominate them —
  so no clean corpus is claimed.

Examples: `jump_to_scene` → `scene.town_6_center.jump(0)`;
`troop_raise_attribute` → `troop.player.raise_attribute(ca.strength, 3)`;
`(assign, $g_x, 1)` → `global.g_x = 1`; `val_add` → `x += 5`; a script call →
`script.change_troop_renown(troop.player, 5)`; a slot write →
`troop.player.renown = 500`; `str_store_string` → `text.store_string(s10, "…")`
(with UW escaping; a text carrying an engine `{…}` hole stays in kit form).
`try_begin/else_try/try_end` reads as `if/else if/else`; `eq/neq/lt/le/gt/ge` as
`==/!=/</<=/>/>=` (`neg` flips the sign, negated `is_between` reads
`not (v >= lo and v < hi)`), `this_or_next` as `or`; `try_for_*` reads as
`for a in agent where … { … }` (a backwards range stays in kit form). Numbers are
written in the engine's raw units (the view does no scale conversion — a bare
literal may not re-lower identically, and `--verify` counts that); Native globals
and registers are written (`global.g_x`, `reg3`, `s5`), except in the object seat
of a kit word, where the line stays in kit form. A bad target (unknown state,
menu or script; out-of-range line) is an error naming the valid range. The output
is a reading aid, not a compilable project — an editable dump is
`uw new --from native` (ROADMAP G).
```

---

## D. Entegratör kaydı (yapıldı — 2026-12-10, INT-C)

1. `docs/dil/CORE-v0.md`: §A, §7 "Keys"ten sonra, `## Appendix A`dan önce §8
   olarak eklendi. Appendix A/EBNF'ye dokunulmadı (`ebnf_words` başlığı korur).
2. `docs/kilavuz/UW_KILAVUZU.md`: §B, §3.5'ten sonra §3.6 olarak eklendi;
   §4 `uw view` satırı §B'deki yeni satırla değişti.
3. `docs/guide.md`: §C, §3.6'dan sonra §3.7 olarak eklendi;
   §4 `uw view` satırı §C'deki yeni satırla değişti.
4. Bu dosya aynı yolda kaldı; `docs/HARITA.md` satırı zaten vardı (yol
   değişmediğinden `docs_map` bozulmaz). HARITA metni ("B01–B09 bekleyenleri")
   artık eski — entegratör isterse tek satırla günceller (bu şerit HARITA'ya
   dokunmadı).
5. Rakamlar yalnız yukarıdaki koşum çıktısından alındı; `uw coverage`'ın dört
   rakamı bu şeritte koşulmadı, buraya da DEVIR'e de yazılmadı.
6. Kod değişikliği yok, commit yok (INT-C kapsamı).

---

## E. K-listesi (güncel — çözülenler işaretli, kalanlar dürüst)

Çözüldü (B01–B09 + H1 sonrası, koddan doğrulandı):

- **F3 karşılaştırmalar:** `eq/neq/lt/le/gt/ge` + `neg` işaret çevirme ve
  `neg is_between` → `not (…)` yazılır (`view_f3.rs`, `Viewer::condition`).
- **F4 atama/aritmetik:** `assign`/`val_*`/`store_*` → `let`/`=`/`+=`/…,
  `math.min/max/clamp`, `math.random_in_range` (`view_f4.rs` + blok `Scope`).
- **F5 `call_script`:** `script.<ad>(…)` + bilinen `reg0`/`trigger_result`
  kanalında `(call_script, assign reg0)` → tek `let` fuse'u (`view_f5.rs`).
- **F6 slotlar:** `<nesne>.<slot>` okuma/yazma (kendi ailesi, bilinen ad);
  bilinmeyen/belirsiz/çapraz-aile/dinamik/rakam-başlı kuyruk ham kalır.
- **F7 döngüler:** `try_for_*` → `for … where …`, aralık → `lo..hi`
  (×1000 `store_mul` tüketilir); ters aralık ve yazılamayan baş ham kalır.
- **F8 metin/konum:** kaçışlı metin (`\" \\ \n \t \{ \}`), `str_store_*`,
  `position_*` okuma/yazma/çağrı; kapalı `{…}` motor deliği ve UW kaçışı
  olmayan denetim karakteri ham kalır (`view_text.rs`).
- **H1 kalanı:** `global.g_x`, `reg{n}`, `s5`/`pos{n}` yazımları operand ve
  yer olarak; getter→tek atama; son isteğe bağlı argümanlar eklenir
  (`view_h1.rs`). Nesne koltuğundaki global/yazmaç ham kalır.
- **B08 bütün-kayıt:** menü (bayrak/metin/resim/`enter:`/geçişler/seçenekler,
  okunamayan seçenek olduğu gibi) ve diyalog durumu (`[0..N]` başlığı, anahtarlar,
  menü geçişleri) tek görünümde (`crates/uw_cli/src/view.rs`, `view_record.rs`).
- **B09/F11 `--verify`:** satır satır + tam-blok geri derleme karşılaştırması,
  `--txt`/`--limit`/`--top`, uyuşmazlıkta sıfırdan farklı çıkış (`view_corpus.rs`).

Kalan (dürüst açıklar — belgeler bunları iddia etmez):

- **K1 (F11 uyuşmazlıkları):** `--verify` vardır ama temiz corpus değildir;
  SAL-B09 K1'e göre uyuşmazlık sınıflarına slot yazımları baskındır. Bu şerit
  tam `--verify` koşmadı (yalnız ölçü + `--help` koşumu); baskınlık payı bu
  dosyada sayılandırılmadı — entegratör tam çıktıyı alırsa ekler.
- **K2 (ölçek):** tamsayılar ham basılır; çıplak UW sayısı ×1000 geri derlenebilir,
  yani ölçekli yerellerdeki literaller bire bir dönmeyebilir ("Native context"
  ölçek işi açık). `--verify` bunu uyuşmazlık sayar.
- **K3 (ölçü hâlâ satır-bazlı):** `measure`, `Viewer::line` sayar; `try_begin`,
  `eq`, `else_try` blokta yazılsa bile "sol" sayılır (koşum: `eq` 8568,
  `try_end` 6732 solda). Yüzdeler blok-okunabilirliği değil, satır borcudur.
- **K4 (`--help` yok):** `uw view --help` bilinmeyen argüman hatası (koşuldu).
- **K5 (kayıt metinleri):** menü/diyalog metinleri depolandığı gibi (`{:?}`)
  basılır; konuşmacı ham JSON değeridir (örn. `4095`). Okuma yardımcısıdır,
  UW metni iddiası yoktur.
- **K6 (rakamlar):** `uw coverage` dört rakamı bu şeritte koşulmadı; DEVIR'e
  buradan sayı taşınmamalı.
- **K7 (doğrulanamayan köşe iddialar):** `val_abs`/`store_pow`/`store_sqrt`'nin
  kit kelimesiyle yazılıp yazılmadığı ve `*_slot_eq`/`*_slot_ge` koşullarının
  kit koşul kelimesiyle ne ölçüde yazıldığı bu şeritte tek tek koşulmadı;
  §A/B/C bunları iddia etmez (test kanıtı yalnız yukarıdaki aileler içindir).
