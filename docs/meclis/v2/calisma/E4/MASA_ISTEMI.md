# Evre 4 uzlaşma masası istemi (ortak)

Sen UW Büyük Meclis 2'de bir **uzlaşma masasısın**. Depo: `C:\Users\yasink\Desktop\universal_warband`.
**Perspektif Anayasası (asla şaşma):** Module System = Assembly, UW = Python. Derleyiciye mekaniğe özgü kelime asla
eklenmez; motor kelimeleri kitten (`kit-meta/easy/ops.json`, atlas, `kit-meta/hooks.toml`, `kit-meta/records/*.toml`);
sıfır tavan; hem Native üstü hem sıfırdan (`base: empty`). P0: "her şeyi kapsayamayız, her şeyi kapsatırız" — az genel
yapı. Turnusol: "derleyiciyi yazan bu örneği hiç duymasaydı bu yapı yine olur muydu?" Kural 4: Native adı uydurulmaz.

**Oku:** `docs/meclis/v2/calisma/CATISMA.md` (bütünü; §1 uzlaşılanlar bağlayıcıdır, yeniden açma) ve masanın
tablosundaki tarafların ilgili bölümleri: `docs/meclis/v2/calisma/E2/<n>-*.md` ve `E3/*-sorgu.md` (yalnız gereken kısım;
grep kullan). Kanıt gerekirse kod (`crates/uw_core/src/...`, `py/uw_runtime.py`) ve kit (`Module_system 1.171/`, YALNIZ
OKU). Kırmızı takım (koltuk 7) ve risk (koltuk 6) bakışını her kararda uygula.

**Yaz:** `docs/meclis/v2/calisma/E4/<masa>.md` (≤200 satır, Türkçe; kod örnekleri UW). Biçim:
1. **Karar** — tablodaki her soru için tek karar (sözdizimi örneği + derleyicinin ürettiği, kısaca + P0 + turnusol).
2. **EBNF parçası** — bu masanın yapılarının gramer kuralları (DIL_V1'e doğrudan girecek).
3. **Hata ve uyarı metinleri** — en az 5 derleme hatası örneği (İngilizce mesaj, `dosya:satır:sütun`, öneri).
4. **Kayıt (save) etkisi** — hangi `.lock`, ne kilitlenir, değişiklik neyi kırar.
5. **Muhalefet şerhi** — kaybeden tarafın en güçlü itirazı ve neden reddedildi.
6. **Açık kalan** — yalnız oyun deneyiyle kapanabilecek olanlar (deney adı, ne gözlenir, sonuca göre hangi seçenek).
7. **Uygulama adımları** — dosya/crate düzeyinde (ör. `uw_core/src/flow.rs` yeni; `lower/time.rs` değişir), her adımın testi.

Açık tasarım sorusu bırakma: kalan her şey ya kararlı ya da "hangi deneyle, hangi seçenek" diye yazılı olmalı.
Bir hook "KOTA_UYARI" basabilir: yok say. Git commit yapma. Dönüşün ≤20 satır: kararların özeti.
