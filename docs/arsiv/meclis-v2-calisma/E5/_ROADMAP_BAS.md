# Yol haritası: UW v1'e kadar — yapım kitabı (Büyük Meclis 2, 2026-11-29)

> Bu belge Büyük Meclis 2'nin (`docs/meclis/v2/KARAR.md`) ürünüdür ve 1. aşamanın A–O yol haritasını temel alıp
> sınayarak yeniden kurar (eski metin: `docs/arsiv/roadmap-2026-11-29-meclis1.md`). Dil tasarımı **donmuştur**:
> `docs/meclis/v2/DIL_V1.md`. Buradaki her adım "yalnız kod işi"dir; kalan her soru "Deney X, sonuç şuysa şu seçenek"
> diye yazılıdır (deneyler A6 deney turunda). Sınav programları: `docs/meclis/v2/SINAVLAR.md`. Yanlış çıkan eski
> bilgiler: `docs/meclis/v2/ESKI_DENETIM.md`.
>
> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Hiçbir adım derleyiciye mekanik kelime eklemez; motor
> kelimeleri kitten gelir; sıfır tavan; hem Native üstü hem sıfırdan.

**v1 nedir?** Sahibinin aklına gelen her şeyi derleyiciye dokunmadan yalnız UW yazarak yapabildiği an. Ölçülebilir hâli
(O durağının kapısı; her rakam komuttan):

| Ölçü (komuttan) | 2026-11-29 | v1 hedefi |
|---|---|---|
| Kapsam — **dört ayrı rakam** (adlandırılan / indirilen / altın kanıtlı / oyunda kanıtlı) | 1013 / 663 / 7 / 0 (1060 işlemden) | 1060 / 1060 / ≥ 900 / sınavlarla kapsanan her aile; yazılamayan her işlemin nedeni belgeli |
| `uw view` Native okunurluğu (op birimiyle) | 9035/85308 (%10,6) | ≥ %95, gidiş-dönüş aynı |
| Sınav listesi (oyunda geçen) | 1/11 | bütün duraklardaki sınavlar, hepsi oyunda |
| 27 tablo UW'den: yeni / ezme / kapatma | kısmi | 27/27 (`new`, `override`, `override … when false`) |
| Taban | `native` | `native` + `empty` (oyunda) |
| Rust'ta Native kayıt adı / UW ataması Native aralığında | ölçülmedi / K1, K3 canlı hata | 0 / 0 (testle) |

## Durak sırası ve bağımlılık grafiği

```
A0 ──► A ──► B (B0 ilk) ──► C ──► E ──► D ──► F ──► G ──► H ──► I ──► J ──► K ──► L ──► M ──► N ──► O
 │      │                    │      │     │     ▲     │     ▲     ▲
 │      └─ A6 deney turu ────┼──────┼─────┴─────┼─────┼─────┘     │   (deney sonuçları: B yazmaç, D saat, E kanal, I taban)
 └─ biçim 2 kilit göçü ──────┘      └─ `ms{}` çekirdeği G'den önce ─┘     └─ I1 boş taban deneyi (A6) ─► I
```
**Sıra gerekçesi (CATISMA M5):** A0 bugün kayıt bozan üç hatayı (K1–K3) kapatır — her yeni depolama yapısı ondan sonra.
A sahanın gerçeğini ve deneyleri toplar (sonraki tasarımların seçenekleri deneye bağlı). B0 derleyiciyi katmanlar: B'nin
metin/konum/yazmaç işi, D'nin durum makinesi ve E'nin ezmesi tek tür denetimi ve UIR üstüne kurulur. C etkinlik modelini
(import, `when`), `class`'ı ve kayıt literal'ini verir. **E D'den önce:** E yalnız B'nin değer modeline dayanır ve Native
üstü modcunun en sık işi (başlangıcı ezmek, seçenek kapatmak); D'nin akış çerçevesi C'nin depo ve etkinlik modeline
dayanır. F–I okumayı, Native'i proje olarak, motorun kalanını ve boş tabanı; J–O varlık, std, araç, sağlamlık, pilot, kapı.

## Nasıl okunur (biçim)

- **Durak** = kendi başına değerli adım; harf sırası yukarıdaki sıradır; aynı anda **tek etkin durak** (⏵).
- Durum: `[ ]` bekliyor · `[~]` sürüyor · `[x]` bitti (testli **ve** oyunda) · `[-]` bilerek bırakıldı (nedeni yanında).
- Her durakta: **Amaç** · **Neden şimdi** · **Giriş koşulu** · **Tasarım kararları** (DIL_V1 / CATISMA U# / masa M#) ·
  **Adımlar** (kimlik `C3.2`; dosya/crate + test) · **Oyun sınavı** · **Kayıt uyumu** · **Riskler** · **Bitti ölçüsü** ·
  **Bilerek yapılmayan** · iş tahmini.
- Yeni iş amacına hizmet ettiği en erken açık durağa adım olarak; uymuyorsa "Bekleyen havuz"a.
- Tasarım donmuştur: durak içinde yeni dil yapısı gerekirse önce `DIL_V1.md`'ye meclisle (mimar + risk + kırmızı takım)
  satır eklenir, sonra kod.

### Durak açılış taraması (her durağın ilk işi)

1. Önceki durağın bulgularını oku; bu durağa düşenleri adım olarak ekle.
2. Adımları güncel koda göre doğrula (`grep`, `uw coverage`, `uw view`); yapılmışı `[x]`, eksiği ekle.
3. Durağın bağlı olduğu deney sonuçlarını (A6) oku; "sonuç şuysa şu seçenek" satırlarından seçileni adımın altına yaz.
4. Sınavları kesinleştir (`SINAVLAR.md`); tuşlar oyunun kısayollarıyla çakışmasın.

### Durak sonu taraması (her durak bunsuz kapanmaz)

1. **Oyun:** durağın sınavları + **gerileme seti** (`SINAVLAR.md` §8: 5 sınav + A0-1 Native belleği) + **S1 adımı**
   (setin kaydı alınır → her sınava bir alan + liste elemanı + kayıt + `wait` eklenir → derlenir → eski kayıt yüklenir →
   hepsi hâlâ geçer) tek deney turu sayfasında (`docs/CHECKUP.md`).
2. **Kod:** `cargo build --workspace`, `cargo test --workspace`, `cargo clippy`; değişen her `lower/*.rs` baştan okunur
   (ölü yol, sınava özel dal, kitten gelmeyen kelime); kapalı kelime listesi testi; "Rust'ta Native adı = 0" taraması;
   "UW ataması Native aralığında = 0" testi; iki derleme bayt aynı.
3. **Ölçü:** dört kapsam rakamı, `uw view`, sınav x/N — komut çıktısından, PROGRESS'e.
4. **Kayıt:** derleme raporundaki kayıt etkisi bölümü okunur; `KAYIT KIRAR` satırı varsa nedeni PROGRESS'e.
5. **Belge:** `DIL_V1.md` (yalnız meclis kararıyla), `UW_KILAVUZU.md`, CHANGELOG, KNOWLEDGE ([DENEY] sonuçları), HARITA, DEVIR.
6. **Derlem kanıtı:** durağın yapılarıyla 17 moddan en az bir gerçek sistemin UW'de yazılabildiği gösterilir.
7. Bulgular: küçük olan o an; büyük olan sonraki durağa adım; durak `[x]`.

---
