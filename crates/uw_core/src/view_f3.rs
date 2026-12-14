//! F3 (ROADMAP §F3): Native akış + koşulun çekirdek dilde okunması — saf metin katmanı.
//!
//! `try_begin / else_try / try_end` → `if / else if / else`; `eq/neq/lt/le/gt/ge` → karşılaştırma ifadesi;
//! `is_between` → `v >= lo and v < hi` (neg: `not (v >= lo and v < hi)`); `this_or_next` → `or`,
//! `neg` → çevrilmiş işleç / `not`.
//!
//! Bu modül bilerek atlasdan ve [`crate::view::Viewer`]den bağımsızdır: argümanlar çağıran tarafından
//! çoktan çekirdek dile çevrilmiş metinler olarak gelir (`Viewer::arg` çıktısı), bu modül yalnız
//! işleç adı + bayraklar + o metinlerden doğru öncelikli koşul ifadesini kurar. Böylece tek başına
//! derlenir ve birim testleri atlas kurulumu olmadan koşar.
//!
//! ## Birleştirme noktası (integratör için)
//!
//! 1. `lib.rs`: `pub mod view_f3;` (tek satır).
//! 2. `view.rs::Viewer::condition`: `eq/gt/ge/is_between` kolları yerine, özellik koşuluna
//!    düşmeden önce `crate::view_f3::condition_part(&op.name, op.neg, &args)` denenir;
//!    `Some(part)` ise `part.text` döner. Özellik koşulu yolu aynen kalır (orada `neg` → `not`
//!    öneki çağıranın işidir; dönen metni `CondPart::atom(...)` ile sarın).
//! 3. `view.rs::conditions_text`: parçalar `CondPart` listesine çevrilir, her parçaya
//!    `with_this_or_next(op.this_or_next)` uygulanır ve sonuç `join_conditions(&parts)` olur.
//!    Eski `members_len` (metinde `" or "` arama) silinebilir; öncelik artık türle taşınır.
//! 4. `view.rs::is_condition`: gövde
//!    `crate::view_f3::is_condition_head(op.neg, op.this_or_next, can_fail)` olur.
//!
//! ## Kural (mevcut `view.rs` geleneği korunur)
//!
//! `neg|eq` → `!=`, `neg|gt` → `<=` gibi bin için işleç çevrilir. Bu anlamsal eşitliktir, op kimliği
//! değildir: `a != b` geri derlenince `neq` olur (`neg|eq` değil). Mirası aynen korur; F11 katı
//! op-kimliğini isterse bu aile için ya `not (a == b)` biçimi ya da anlamsal eşdeğerlik muafiyeti
//! ayrıca kararlaştırılmalıdır (bkz. SAL-B01 raporu K öğesi).

/// Bir koşul parçasının bağlama önceliği: neden parantez gerekip gerekmediği metin aramak yerine
/// türle bilinir. `Atom` tek koşuldur (karşılaştırma, özellik koşulu, `not (...)`); `And` içinde
/// `and` taşıyan tek bir Native koşuludur (`is_between`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prec {
    Atom,
    And,
}

/// Birleştirilecek tek koşul: metni, sıradakine `this_or_next` ile bağlı olup olmadığı ve önceliği.
#[derive(Debug, Clone, PartialEq)]
pub struct CondPart {
    pub text: String,
    pub this_or_next: bool,
    pub prec: Prec,
}

impl CondPart {
    /// Tek atom koşul (`x == 0`, `agent.is_alive`, `not (x >= 1 and x < 5)`).
    pub fn atom(text: impl Into<String>) -> CondPart {
        CondPart { text: text.into(), this_or_next: false, prec: Prec::Atom }
    }

    /// İçinde `and` olan tek koşul (`x >= lo and x < hi`, yani `is_between`).
    pub fn and_expr(text: impl Into<String>) -> CondPart {
        CondPart { text: text.into(), this_or_next: false, prec: Prec::And }
    }

    /// Parçayı sıradaki koşulla `or` ile bağlar (Native `this_or_next|`).
    pub fn with_this_or_next(mut self, this_or_next: bool) -> CondPart {
        self.this_or_next = this_or_next;
        self
    }
}

/// İkili karşılaştırmanın (düz, `neg` işaretli) işleci. Yalnız yedi kanonik karşılaştırma adı:
/// düşürmenin ürettiği küme (`cond.rs` `eq/neq/lt/le/gt/ge` + `is_between`) ile bire bir.
fn comparison_sign(name: &str, neg: bool) -> Option<&'static str> {
    Some(match (name, neg) {
        ("eq", false) | ("neq", true) => "==",
        ("eq", true) | ("neq", false) => "!=",
        ("lt", false) | ("ge", true) => "<",
        ("lt", true) | ("ge", false) => ">=",
        ("le", false) | ("gt", true) => "<=",
        ("le", true) | ("gt", false) => ">",
        _ => return None,
    })
}

/// `is_between(v, lo, hi)`: düzken `v >= lo and v < hi`, `neg` iken `not (v >= lo and v < hi)`.
/// İki argümanlı karşılaştırmalar ve bilinmeyen adlar `None` (çağıran özellik koşuluna düşer).
pub fn condition_part(name: &str, neg: bool, args: &[String]) -> Option<CondPart> {
    if name == "is_between" {
        let [value, lo, hi] = args else { return None };
        return Some(if neg {
            // De Morgan açılımı (`v < lo or v >= hi`) yerine tek koşulun değili: gruplaşma görünür kalır
            // ve metin zaten parantezli olduğu için her bağlamda atom gibi davranır.
            CondPart::atom(format!("not ({value} >= {lo} and {value} < {hi})"))
        } else {
            CondPart::and_expr(format!("{value} >= {lo} and {value} < {hi}"))
        });
    }
    let sign = comparison_sign(name, neg)?;
    let [a, b] = args else { return None };
    Some(CondPart::atom(format!("{a} {sign} {b}")))
}

/// İkili karşılaştırmanın metni (`eq/neq/lt/le/gt/ge`); `is_between` dahil değil, ona [`condition_part`].
pub fn comparison_expr(name: &str, neg: bool, args: &[String]) -> Option<String> {
    let sign = comparison_sign(name, neg)?;
    let [a, b] = args else { return None };
    Some(format!("{a} {sign} {b}"))
}

/// Koşul dizisini tek ifadeye kurar: `this_or_next` parçayı sıradakine `or` ile bağlar, öbür
/// sınırlar `and`dir. Motor anlamı: `(this_or_next|A, B, C)` = `(A or B) and C`.
///
/// Dönüş kuralları:
/// - boş dizi → `None`;
/// - son parça `this_or_next` ise → `None` (bağlanacak sıradaki koşul yok; sessizce düşürmek
///   yanlış anlam yazar, çağıran kit biçiminde bırakmalıdır);
/// - çok parçalı `or` grubu, `and`lerin arasında parantezlenir; `and` taşıyan üye çok parçalı
///   `or` grubunun içinde parantezlenir. Öncelik dilde `or < and < not < karşılaştırma`dır
///   (`parse.rs` `or_expr → and_expr → not_expr → cmp_expr`), parantezler bu sıraya göre yeterlidir.
///
/// Ön koşul: her parçanın metni atom düzeyde yazılmış bir ifadedir (çağıran `Viewer::arg` gibi
/// yalnız ad/sayı/sabit üretir); içinde üst düzey `and`/`or` taşıyan tek metin [`Prec::And`] ile işaretlenir.
pub fn join_conditions(parts: &[CondPart]) -> Option<String> {
    if parts.is_empty() || parts.last().is_some_and(|part| part.this_or_next) {
        return None;
    }
    // `this_or_next` olmayan parçada grup kapanır: gruplar `and`, grup içi `or` ile birleşir.
    let mut groups: Vec<Vec<&CondPart>> = vec![Vec::new()];
    for part in parts {
        groups.last_mut()?.push(part);
        if !part.this_or_next {
            groups.push(Vec::new());
        }
    }
    groups.retain(|group| !group.is_empty());
    let several = groups.len() > 1;
    let mut rendered = Vec::with_capacity(groups.len());
    for group in groups {
        let multi = group.len() > 1;
        let members: Vec<String> = group
            .into_iter()
            .map(|part| {
                if multi && part.prec == Prec::And {
                    format!("({})", part.text)
                } else {
                    part.text.clone()
                }
            })
            .collect();
        let joined = members.join(" or ");
        // `or` grubu `and`lerin yanındaysa parantez şarttır; tek grupken gereksizdir.
        rendered.push(if several && multi { format!("({joined})") } else { joined });
    }
    Some(rendered.join(" and "))
}

/// `try_begin` başındaki bir op koşul mu: `neg`li ya da `this_or_next`li her op, öbür türlü
/// atlasda `can_fail` işaretli olanlar. Motor yanlış işaretli koşulu grubun başına geçirmez;
/// burası yalnız görüntülemenin başlık sezgisidir.
pub fn is_condition_head(neg: bool, this_or_next: bool, can_fail: bool) -> bool {
    neg || this_or_next || can_fail
}

/// Dal başlığı: ilk dal `if … {`, sonraki dallar `} else if … {`.
pub fn if_head(first: bool, cond: &str) -> String {
    if first {
        format!("if {cond} {{")
    } else {
        format!("}} else if {cond} {{")
    }
}

/// Koşulsuz `else_try` dalının başlığı.
pub const ELSE_HEAD: &str = "} else {";

/// `try_end`in kapanışı.
pub const CLOSE_HEAD: &str = "}";

/// Görüntülenemeyen koşulların başlığı: kit koşulları ilk daldaysa `if (kit conditions) {`,
/// sonrakilerde `} else if (kit conditions) {`. Çağıran ham koşulları ayrıca yorum satırı basar.
pub fn kit_head(first: bool) -> String {
    if first {
        "if (kit conditions) {".to_owned()
    } else {
        "} else if (kit conditions) {".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn atom(text: &str) -> CondPart {
        CondPart::atom(text)
    }

    fn ton(text: &str) -> CondPart {
        CondPart::atom(text).with_this_or_next(true)
    }

    // ---- ikili karşılaştırmalar: düz ve neg'li on iki biçim ----

    #[test]
    fn every_binary_comparison_and_its_negation() {
        let cases = [
            ("eq", false, "x == 0"),
            ("eq", true, "x != 0"),
            ("neq", false, "x != 0"),
            ("neq", true, "x == 0"),
            ("lt", false, "x < 0"),
            ("lt", true, "x >= 0"),
            ("le", false, "x <= 0"),
            ("le", true, "x > 0"),
            ("gt", false, "x > 0"),
            ("gt", true, "x <= 0"),
            ("ge", false, "x >= 0"),
            ("ge", true, "x < 0"),
        ];
        for (name, neg, want) in cases {
            assert_eq!(
                comparison_expr(name, neg, &args(&["x", "0"])).as_deref(),
                Some(want),
                "{name} neg={neg}"
            );
            assert_eq!(condition_part(name, neg, &args(&["x", "0"])).unwrap().text, want, "{name}");
        }
    }

    #[test]
    fn plain_neq_lt_le_are_written_not_left_in_kit_form() {
        // UW `a != b` / `a < b` / `a <= b` düşürmede `neq`/`lt`/`le` op'u üretir (cond.rs compare);
        // eski görünüm yalnız `neg|eq/gt/ge` çevirdiği için bu üçü hep kit biçiminde kalıyordu.
        assert_eq!(comparison_expr("neq", false, &args(&["x", "1"])).as_deref(), Some("x != 1"));
        assert_eq!(comparison_expr("lt", false, &args(&["x", "1"])).as_deref(), Some("x < 1"));
        assert_eq!(comparison_expr("le", false, &args(&["x", "1"])).as_deref(), Some("x <= 1"));
    }

    #[test]
    fn comparison_arity_is_exact_and_unknown_names_fall_back() {
        assert_eq!(comparison_expr("eq", false, &args(&["x"])), None);
        assert_eq!(comparison_expr("eq", false, &args(&["x", "1", "2"])), None);
        assert_eq!(condition_part("ge", false, &args(&[])), None);
        // özellik koşulu çağıranın işi: bilinmeyen ad burada `None` kalmalı
        assert_eq!(condition_part("party_is_active", false, &args(&["p"])), None);
        assert_eq!(condition_part("party_is_active", true, &args(&["p"])), None);
        // çift `neg` etkisi yok: `neg|this_or_next|eq` birleşimi parçada tek başına taşınmaz,
        // `this_or_next` çağıran tarafından `with_this_or_next` ile konur.
    }

    // ---- is_between ----

    #[test]
    fn is_between_plain_and_negated() {
        let plain = condition_part("is_between", false, &args(&["x", "1", "5"])).unwrap();
        assert_eq!(plain.text, "x >= 1 and x < 5");
        assert_eq!(plain.prec, Prec::And);

        let neg = condition_part("is_between", true, &args(&["x", "1", "5"])).unwrap();
        assert_eq!(neg.text, "not (x >= 1 and x < 5)");
        assert_eq!(neg.prec, Prec::Atom, "zaten parantezli: çift parantez almamalı");

        assert_eq!(condition_part("is_between", false, &args(&["x", "1"])), None);
        assert_eq!(comparison_expr("is_between", false, &args(&["x", "1", "5"])), None);
    }

    // ---- join_conditions ----

    #[test]
    fn joins_single_and_pure_chains_without_parens() {
        assert_eq!(join_conditions(&[atom("a")]).as_deref(), Some("a"));
        assert_eq!(join_conditions(&[atom("a"), atom("b")]).as_deref(), Some("a and b"));
        assert_eq!(join_conditions(&[ton("a"), atom("b")]).as_deref(), Some("a or b"));
        assert_eq!(join_conditions(&[ton("a"), ton("b"), atom("c")]).as_deref(), Some("a or b or c"));
        assert_eq!(
            join_conditions(&[atom("a"), atom("b"), atom("c")]).as_deref(),
            Some("a and b and c")
        );
    }

    #[test]
    fn joins_mixed_groups_with_parens_only_where_needed() {
        // mevcut view.rs testinin beklediği biçimle aynı (bkz. tests/view.rs a_try_block_reads_as_if_else)
        let parts = [ton("town == party.town_6"), atom("town == party.main_party"), atom("x != 0")];
        assert_eq!(
            join_conditions(&parts).as_deref(),
            Some("(town == party.town_6 or town == party.main_party) and x != 0")
        );
        assert_eq!(
            join_conditions(&[atom("a"), ton("b"), atom("c")]).as_deref(),
            Some("a and (b or c)")
        );
        assert_eq!(
            join_conditions(&[ton("a"), atom("b"), ton("c"), atom("d"), atom("e")]).as_deref(),
            Some("(a or b) and (c or d) and e")
        );
    }

    #[test]
    fn and_member_inside_or_group_is_parenthesised_atom_member_is_not() {
        let between = condition_part("is_between", false, &args(&["x", "1", "5"]))
            .unwrap()
            .with_this_or_next(true);
        assert_eq!(
            join_conditions(&[between.clone(), atom("y == 0")]).as_deref(),
            Some("(x >= 1 and x < 5) or y == 0")
        );
        // `and` üyesiyle kurulan grup `and`lerin arasındaysa çift katman parantez almaz:
        // üye parantezi + grup parantezi tek katmanda birleşir.
        assert_eq!(
            join_conditions(&[between.clone(), atom("y == 0"), atom("z == 0")]).as_deref(),
            Some("((x >= 1 and x < 5) or y == 0) and z == 0")
        );

        let neg_between = condition_part("is_between", true, &args(&["x", "1", "5"]))
            .unwrap()
            .with_this_or_next(true);
        assert_eq!(
            join_conditions(&[neg_between, atom("y == 0")]).as_deref(),
            Some("not (x >= 1 and x < 5) or y == 0")
        );
    }

    #[test]
    fn trailing_this_or_next_and_empty_cannot_be_written() {
        assert_eq!(join_conditions(&[]), None);
        assert_eq!(join_conditions(&[ton("a")]), None, "bağlanacak sıradaki koşul yok");
        assert_eq!(join_conditions(&[atom("a"), ton("b")]), None);
    }

    // ---- başlık sezgisi ve dal başlıkları ----

    #[test]
    fn condition_head_classification() {
        assert!(is_condition_head(false, false, true), "can_fail koşuldur");
        assert!(is_condition_head(true, false, false), "neg'li öndedir");
        assert!(is_condition_head(false, true, false), "this_or_next'li öndedir");
        assert!(!is_condition_head(false, false, false), "düz işlem gövdededir");
    }

    #[test]
    fn branch_heads_match_the_existing_view_format() {
        assert_eq!(if_head(true, "x == 0"), "if x == 0 {");
        assert_eq!(if_head(false, "x == 0"), "} else if x == 0 {");
        assert_eq!(ELSE_HEAD, "} else {");
        assert_eq!(CLOSE_HEAD, "}");
        assert_eq!(kit_head(true), "if (kit conditions) {");
        assert_eq!(kit_head(false), "} else if (kit conditions) {");
    }

    // ---- doğruluk tablosu: üretilen metni bağımsız küçük ayrıştırıcıyla okuyup işleç tablosuyla karşılaştır ----

    /// `a/b/c` atomları, `and/or/not`, parantez içeren metni dil önceliğiyle (`or < and < not`)
    /// değerlendirir. Üretim kodunun gruplamasını paylaşmaz; yalnız metni okur.
    fn eval_rendered(text: &str, env: &dyn Fn(&str) -> bool) -> bool {
        let tokens: Vec<String> = text
            .replace('(', " ( ")
            .replace(')', " ) ")
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let mut pos = 0usize;
        fn peek<'a>(tokens: &'a [String], pos: &mut usize) -> Option<&'a str> {
            tokens.get(*pos).map(String::as_str)
        }
        fn or(tokens: &[String], pos: &mut usize, env: &dyn Fn(&str) -> bool) -> bool {
            let mut value = and(tokens, pos, env);
            while peek(tokens, pos) == Some("or") {
                *pos += 1;
                value = and(tokens, pos, env) || value;
            }
            value
        }
        fn and(tokens: &[String], pos: &mut usize, env: &dyn Fn(&str) -> bool) -> bool {
            let mut value = not(tokens, pos, env);
            while peek(tokens, pos) == Some("and") {
                *pos += 1;
                value = not(tokens, pos, env) && value;
            }
            value
        }
        fn not(tokens: &[String], pos: &mut usize, env: &dyn Fn(&str) -> bool) -> bool {
            if peek(tokens, pos) == Some("not") {
                *pos += 1;
                !not(tokens, pos, env)
            } else {
                primary(tokens, pos, env)
            }
        }
        fn primary(tokens: &[String], pos: &mut usize, env: &dyn Fn(&str) -> bool) -> bool {
            match peek(tokens, pos) {
                Some("(") => {
                    *pos += 1;
                    let value = or(tokens, pos, env);
                    assert_eq!(peek(tokens, pos), Some(")"), "parantez kapanmalı: {tokens:?}");
                    *pos += 1;
                    value
                }
                Some(word) => {
                    *pos += 1;
                    env(word)
                }
                None => panic!("ifade yarım kaldı: {tokens:?}"),
            }
        }
        let value = or(&tokens, &mut pos, env);
        assert_eq!(pos, tokens.len(), "artık belirteç kaldı: {text:?}");
        value
    }

    #[test]
    fn rendered_joins_match_the_engine_truth_tables() {
        // Her kalıp: parçalar, beklenen el yazısı formül. 3 değişkenin 8 satırı taranır.
        let patterns: Vec<(Vec<CondPart>, Box<dyn Fn(bool, bool, bool) -> bool>)> = vec![
            (vec![ton("a"), atom("b"), atom("c")], Box::new(|a, b, c| (a || b) && c)),
            (vec![atom("a"), ton("b"), atom("c")], Box::new(|a, b, c| a && (b || c))),
            (vec![ton("a"), ton("b"), atom("c")], Box::new(|a, b, c| a || b || c)),
            (vec![atom("a"), atom("b"), atom("c")], Box::new(|a, b, c| a && b && c)),
            (
                vec![CondPart::and_expr("a and b").with_this_or_next(true), atom("c")],
                Box::new(|a, b, c| (a && b) || c),
            ),
            (
                vec![
                    CondPart::and_expr("a and b").with_this_or_next(true),
                    atom("c"),
                    atom("a"),
                ],
                Box::new(|a, b, c| ((a && b) || c) && a),
            ),
            (
                vec![CondPart::atom("not (a and b)").with_this_or_next(true), atom("c")],
                Box::new(|a, b, c| !(a && b) || c),
            ),
            (
                vec![CondPart::atom("not a").with_this_or_next(true), atom("b"), atom("c")],
                Box::new(|a, b, c| (!a || b) && c),
            ),
        ];
        for (parts, formula) in &patterns {
            let text = join_conditions(parts).expect("kalıp yazılabilir olmalı");
            for bits in 0..8u8 {
                let (a, b, c) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                let env = |word: &str| match word {
                    "a" => a,
                    "b" => b,
                    "c" => c,
                    other => panic!("bilinmeyen atom {other}"),
                };
                assert_eq!(
                    eval_rendered(&text, &env),
                    formula(a, b, c),
                    "{text:?} a={a} b={b} c={c}"
                );
            }
        }
    }
}
