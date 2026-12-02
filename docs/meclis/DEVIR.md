# Devir (`2026-12-02`: CodeRabbit CLI kalıcı kurulumu + ilk 18 bulgu + sıfır-Rust `v0.1.0` Windows sürümü; sıradaki derleyici: S durağı / A0 / Free Company 2. tur)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0).
> **Dil tasarımı donmuştur:** `docs/meclis/v2/DIL_V1.md` (kararname 2026-11-29). Yeni yapı/kelime yalnız meclisle önce oraya.

## Neredeyiz

- **CodeRabbit CLI (kalıcı ekip üyesi, 2026-12-02):** `before-coderabbit` geri dönüş etiketi (`baee577`) alındı; `.coderabbit.yaml` yaşayan mimari/tasarım belgelerini bağlam olarak açık bırakıp yalnız ağır arşiv/üretilmiş/fixture/lock klasörlerini dışlar ve ucu açık ilke düzeyinde serbest analiz yaptırır. Otomatik akış ve ilerleme karar matrisi `AGENTS.md`, `.evrim/otonom/KARARNAMELER.md`, `docs/DEVELOPMENT.md`, `docs/WORKER.md`'de; evrimsel kullanım dersleri `.evrim/otonom/DERSLER.md`'de. İlk `coderabbit-rapor.md`'deki 18 bulgunun tamamı düzeltilip `--fresh --gate major` (`exit 0`) ile doğrulandı.
- **Sıfır-Rust Windows sürümü (`v0.1.0`, 2026-12-02):** Rust bilmeyen kullanıcılar için `uw setup` (resmî TaleWorlds Module System 1.171'i otomatik indirir, SHA-256 doğrular, güvenli açar, gömülü `atlas_dump.py` ile `atlas.json` üretir), gömülü 27 kayıt şeması + `lib/core.uw`, mod/features içinden çıplak `uw build` / `uw check` desteği, genişletilmiş Steam VDF / Registry / GOG bulucu ve `.github/workflows/release.yml` eklendi. `v0.1.0` etiketi hem `uw-v0.1.0-windows-x64.zip` (statik CRT `uw.exe` + kırpılmış taşınabilir Python 2.7.18 + örnek modlar) hem de oynanmaya hazır `uw-v0.1.0-examples-compiled.zip` (`company` ve `alex` `.txt` çıktıları) yayınlayıp Discord duyurusunu tetikler.
- **Amiral gemisi mod** `examples/company/` (Free Company of Calradia): 11 dosya, kitle derlenir (`32` `.txt` çıktı). 1. oyun turu derleyici hataları + CodeRabbit bulguları (savaş başı sıfırlama, rank-3 lord selamı, haritada görev düğmesi gizleme) düzeltildi. 2. tur bulguları `docs/CHECKUP.md` > "Free Company: 2. turun bulguları" (9 madde; önce X'e basınca boş parşömen kalması).
- **L&D anlatı atlası** (yerel, depoya girmez: `ornek mod mekanik arastirmasi (stres testi)/ligh and darkness bastan sona tum hikaye/`): Chapter I'in 13 sahne kartı. **Amacı:** v1 bitince ROADMAP > **P** kör sınavı (S1'de okunmaz; S1 girdisi `light-and-darkness-report/`).
- **DeepSeek anlam verisi** `kit-meta/anlam/`: işlemler 1057/1060, kancalar, slot 569, global 793, S1 kit kopya kâğıdı (113 mekanik), S2 MS tarafı, motor tuzakları (`py/anlam_check.py` ile denetli).

## Son durum (2026-12-02 akşam, limit bitti)

- **A0 tamam** (A0.1–A0.11 `[x]`; CodeRabbit denetimi temiz). **Stop S1 + S2 tamam** (`STRES_LND.md`: 95 tam / 6 kısmen / 2 motor sınırı / 3 doğrulanmadı / 7 kapsam dışı). **Free Company #1–#7 düzeldi**, 3. oyun turu `CHECKUP.md` başında.
- **Sıradaki:** S3 sadeleştirme meclisi (`S3_GUNDEM.md` G1–G9; `DIL_V1.md` donmuş, meclissiz değişmez) → S4; paralel: sahibinin Free Company 3. tur ve A0-1 oyun denemesi. Aşağıdaki "Sıradaki derleyici işi" listesi eskidir: S1/S2 ve A0 bitti.
- Antigravity kota okuyamaz; CodeRabbit kotası `coderabbit usage` ile okunur (10/saat).

## Sıradaki derleyici işi (ROADMAP sırasıyla; eski liste, üstteki "Son durum" önceliklidir)

1. **⏵ Önce: S — Stres sınavı ve kolaylık turu (`docs/ROADMAP.md` > S; kod yok, tasarım kilidi):**
   - `STRES_LND.md` (113 mekanik, H1 ✅), S2 10 mekanik listesi (H2 ✅) ve `S3_GUNDEM.md` (H3 ✅) hazır.
   - **S1** (L&D 11 bölüm v1 ile yazım) → **S2** (Native / bugünkü UW / v1 kolaylık ölçümü) → **S3** (sadeleştirme meclisi → `DIL_V1.md`) → **S4** (tutarlılık geçişi).
2. **Sonra: A0 — Native belleği ve Anayasa temizliği (`docs/ROADMAP.md` > A0):**
   - A0.2 ve A0.3 kısmen tamamlandı; kalanlar: **A0.1 / A0.4** (`kit-meta/slot_bases.toml` + "UW ataması Native aralığında = 0" testi), **A0.5** (`--relock-native` + `.lock` kayıp koruması), **A0.6** (yazmaç ölçümü `s`/`pos`/`reg`, `pos63` yasağı zaten devrede), **A0.7** (`hardwired.toml` eksikleri), **A0.8** (olay–tablo eşlemesi), **A0.9** (Rust'ta Native adı = 0; `aspects.toml` tamam), **A0.10** (`cooldown`/`alt` Anayasa temizliği), **A0.11** (kapalı kelime listesi + determinizm).
3. **Paralel/seçenek — Free Company 2. tur bulguları (`docs/CHECKUP.md`):**
   - Önce #1 (X'e basınca boş parşömen kalması — makro/mikro ayrımı kitte doğrulanarak), sonra #2–#8 mod/sunum iyileştirmeleri.

## Çalışma düzeni ve notlar

- **CodeRabbit CLI:** Kod dosyası değişen her derleyici geliştirme turunun sonunda otomatik çalışır (`$startCommit = git rev-parse HEAD` → test + commit → `coderabbit review --agent --committed --base-commit $startCommit --gate major`). Yalnız `.md`/belge veya sürüm paketleme adımlarında kota korunur.
- **Okuma sırası (Büyük Meclis 2):** `docs/meclis/v2/SABAH.md` → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` → `SINAVLAR.md`.
- **Sahibine ait karar bekleyenler:** H6 (`examples/alex` yerel dokunulmayacak dosyalar) ve H7 (`SABAH.md`/`DIL_V1.md` okuma). `examples/alex/*.uw` sahibinin onayı olmadan değiştirilmez.
- **Depo ve push:** `origin` = `github.com/RobloxPro1453/uw-lang`, yerel `master` → uzak `main`. Testler yeşilken commit + `git push origin master:main`.
