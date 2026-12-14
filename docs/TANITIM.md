# Tanıtım ve arama motoru (SEO) kılavuzu

Amaç: "uwlang", "warband modding language", "warband module system alternative" aranınca UWLANG çıksın. Bu belge hazır
metinleri ve kontrol listesini tutar; sahibi paylaşır, yazı içeriğini ben (Claude) hazırlarım.

## Ad kuralı

Her yerde aynı: **UWLANG** (kısa: UW; dosyalar `.uw`). Tek başına "uwlang" belirsiz, bu yüzden metinde hep "UWLANG" ile
birlikte **Warband** geçsin ("UWLANG Warband", "UWLANG programming language"). Aranan sözcükler: Warband modding,
Mount & Blade Warband mod, Module System, module system alternative, Warband programming language, Warband mod compiler.

## Yapıldı (2026-12-02)

- GitHub About: açıklama, site, topics (`warband`, `warband-mods`, `mount-and-blade`, `module-system`, `modding-tools`,
  `modding`, `programming-language`, `compiler`, `rust`); sosyal önizleme görseli.
- README: ilk satır H1, tanım paragrafı, site rozeti, alt metinli banner, SSS bölümü.
- **2026-12-05:** README baştan tasarlandı (sahibinin isteği: resmi dil, az yazı, görsel ağırlıklı). Başlık banner + "A
  programming language for Mount & Blade: Warband modding" (arama sözcükleri burada), SSS kaldırıldı. Görseller
  `assets/readme/` (parşömen zemin, mürekkep, arma renkleri: azure `#2f5d8a`, gules `#a23b2a`, vert `#3e7b4f`, or `#b8892b`,
  purpure `#6e4a7e`; serif yazı). `progress.svg` yol haritasından ölçülerek üretilir; ilerleme değişince yeniden üretilmeli.

## Sırada (sahibi yapar; metinler aşağıda)

1. **Release:** GitHub > Releases > "Draft a new release": etiket `v0.1.0-preview`, başlık "UWLANG 0.1 preview", metin: aşağıdaki
   kısa tanım + "pre-release, not for important saves". (Release sayfaları ayrıca indekslenir.)
2. **TaleWorlds forumu** (Mount & Blade Warband > Module System / modding bölümü): İngilizce konu, aşağıdaki taslak.
3. **ModDB**: araç/proje sayfası aç; Free Company modu hazır olunca onu ayrıca yayınla ("made with UWLANG" + depo linki).
4. **Reddit** (r/mountandblade, r/gamedev): aynı taslağın kısası; kendini tanıtma kurallarına bak, önce forum.
5. **Site:** Google Search Console'a `uwlang.manus.space`'i ekle ve adresini gönder; sayfa `<title>` ve `description`
   İngilizce sürümde de "UWLANG — programming language for Mount & Blade: Warband modding" olsun; alan adı alınırsa
   (ör. `uwlang.dev`) siteyi oraya taşıyıp GitHub About'taki adresi güncelle.
6. **Video:** 2-3 dakikalık ekran kaydı "UWLANG ile Warband modu": başlık "UWLANG: write Mount & Blade Warband mods in
   readable code"; açıklamaya depo ve site linki.
7. **Discord**: sunucu açıklamasına ve sabit mesaja depo linki.

Sahte yıldız ya da satın alınmış bağlantı yok (arama motoru cezalandırır).

## Taslak: forum / Reddit (İngilizce)

**Başlık:** UWLANG: a programming language for Warband modding (compiles to the official Module System 1.171)

**Metin:**

Warband's Module System is basically assembly: you track registers and slot numbers by hand, write every fraction as a
fixed-point integer, and one reused slot can silently corrupt a mod. I've been building UWLANG, an open-source language
and compiler that sits on top of it, the way Python sits on top of the machine.

You write readable code:

```
on game.start {
    player.add_gold(300)
}
```

and the compiler produces ordinary Module System source, which the kit's own scripts build. Engine words come straight
from the kit (all 1,060 operations are reachable), so nothing is invented, and mistakes are reported as file:line errors.
It works for mods on top of Native and for total conversions.

To prove it on something real, I wrote a full mod in it: *Free Company of Calradia*, a mercenary-company mod (about 3,000
lines of UWLANG, 14,000 lines of generated Module System): renown and ranks, wages, contracts, battle cry, a story arc and
nine screens. It is still being play-tested, and finding bugs in it has been the best way to harden the compiler.

It is pre-release (don't use it for saves you care about), free for noncommercial use (PolyForm Noncommercial 1.0.0).
Repo: https://github.com/RobloxPro1453/uw-lang · Site: https://uwlang.manus.space · Discord: https://discord.gg/cjKbchTa2c

Feedback welcome, especially from people who have written Module System mods: what is the most painful thing you'd want
a language to take away?

## Taslak: GitHub release notu

UWLANG 0.1 preview: an open-source programming language and compiler for Mount & Blade: Warband modding. Write `.uw`
code, get the official Module System 1.171 output. Includes the compiler (`uw`), the language reference, and the
*Free Company of Calradia* example mod. Pre-release: do not use it with saves you care about.

## Taslak: video açıklaması

UWLANG is an open-source programming language for Mount & Blade: Warband modding. In this video: the same mod feature in
raw Module System and in UWLANG, then a look at Free Company of Calradia, a mod written entirely in UWLANG.
Repo: https://github.com/RobloxPro1453/uw-lang · Site: https://uwlang.manus.space
