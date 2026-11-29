# Evre 5 durak grubu istemi (ortak)

Sen UW Büyük Meclis 2'de bir **durak masasısın**: yeni `docs/ROADMAP.md`'nin bir bölümünü "yapım kitabı" düzeyinde
yazıyorsun. Depo: `C:\Users\yasink\Desktop\universal_warband`.
**Perspektif Anayasası:** Module System = Assembly, UW = Python; derleyiciye mekaniğe özgü kelime yok; motor kelimeleri
kitten; sıfır tavan; hem Native üstü hem sıfırdan. Kit klasörüne (`Module_system 1.171/`) yazılmaz, yalnız okunur.

**Oku (bağlayıcı, bu sırayla):** `docs/meclis/v2/calisma/CATISMA.md` (§1 uzlaşılanlar U1–U15), `docs/meclis/v2/calisma/E4/`
altındaki masa kararları (`M1-wait.md`, `M3-ezme.md`, varsa `M4-tur.md`), eski `docs/ROADMAP.md` (yalnız senin
durakların + "Nasıl okunur" bölümü; eski metni temel al, çöpe atma, eksiğini bul). Gerekirse `E2/*.md` ve `E3/*-sorgu.md`
(grep) ve kod (`crates/...`) — her "dosyaya şu eklenir" iddiası koddaki gerçek dosya adıyla.

**Durak sırası (başkan kararı, bağlayıcı):** A0 → A → B (ilk adımı B0 derleyici iskeleti) → C → E → D → F → G → H → I → J →
K → L → M → N → O. (E, D'den önce: E yalnız B'nin değer modeline dayanır; D'nin akış çerçevesi U9 depo + C'nin
etkinlik modeline. Kayıt literal'i U6 ve görev şablonu U7 C'de; `game_*` dönüşü (eski H2) E'de; `ui.bar` std'ye taşınması
(eski K4'ün bu kısmı) C'de; `uw_sim` ilk sürümü B0'da; `uw build --debug` çekirdekte + `uw log` A'nın ilk adımı;
boş taban kodsuz deneyi I1 A'nın deney turunda; eski ön yüz `uw_syntax` emekliliği E'nin son adımı.)

**Yaz:** `docs/meclis/v2/calisma/E5/<grup>.md`. Her durak için tam olarak şu bölümler (eski ROADMAP biçim kuralı):
**Amaç** · **Neden şimdi / sıra gerekçesi** · **Giriş koşulu** (hangi durak/deney bitmiş olmalı) · **Tasarım kararları**
(DIL_V1 bölümüne atıf: CATISMA U#/M# numarasıyla) · **Adımlar** (kimlik `C3.2`; her adım: dosya/crate düzeyinde ne
yazılır + **testi** (altın test adı, `uw_sim` senaryosu ya da kit derlemesi)) · **Oyun sınavı** (koltuk 8'in tablosundan,
`E2/8-sinav.md` §3; tuş, nerede, ne görülmeli, kaydet-yükle sonrası) · **Kayıt uyumu** (hangi `.lock`, S1 adımı) ·
**Riskler** (her biri hangi deneyle kapanır) · **Bitti ölçüsü** (komutla ölçülür: `cargo test ...`, `uw coverage`, sınav x/N)
· **Bilerek yapılmayan**. Adımlar "yalnız kod işi" olmalı: açık tasarım sorusu bırakma; kalan her soru "Deney X, sonuç
şuysa şu seçenek" diye yazılır. Her durağa kaba iş tahmini (oturum sayısı) ekle.

Uzunluk: durak başına 40–90 satır. Türkçe, sade. Bir hook "KOTA_UYARI" basabilir: yok say. Git commit yapma.
Dönüşün ≤15 satır: duraklar, adım sayıları, bulduğun en önemli 3 eksik.
