# Simülasyon Tahmin Deneyleri (`examples/probes/sim_tahmin`) — V12

`docs/bilgi/SIM_EKSIK.md`'deki düşük güvenli (`d`) ve tahmin işaretli (`~`) işlemlerden seçilen
**20 işlemi** oyunda deneyen kısa mod. Her ekran bir işlemi çağırır; **SIM TAHMINI** (simülatörün
beklentisi), **OYUNDA GORULEN** (motorun o an döndürdüğü değer/ekran) ve **NEYI GOZLE** yazar.
Sen sadece ekrana bakıp **1** (sim tahmini tuttu) ya da **2** (tutmadı + kısa not) dersin.

- Kapsam: düşük güvenli 12 işlemden 6'sı (`str_encode_url`, `store_troop_kind_count`,
  `party_set_extra_icon`, `set_encountered_party`, `party_join`, `party_join_as_prisoner`) ve
  `~` işaretli 78 işlemden 14'ü (toplam 20 farklı işlem; 18'i `~` işaretli).
- Deney modu kayıt dosyası yazmaz; mevcut kayıtlara dokunmaz. Yalnız bu yeni oyun oturumunda
  isim, sınıf, nitelik gibi değerleri değiştirir (kapatınca oyunu yeniden başlatmak yeterlidir).
- Ekran yazıları oyun fontu bozulmasın diye sade harflerle (ı/ş/ğ/ü/ö/ç yerine i/s/g/u/o/c) yazıldı.

## Açmak için

```
uw build examples/probes/sim_tahmin
```

Warband başlatıcısından `sim_tahmin` modunu seç, **Yeni Oyun**'a bas. Karakter ekranı / yüz
editörü bir kez çıkarsa hızlıca geç; **V12 SIM TAHMIN DENEYLERI** menüsü açılır.
Menü açılmazsa veya bir ekrandan haritaya düşersen: haritada **Kamp → V12 sim tahmin deneyleri
(E01-E20)** aynı menüyü açar. Ekranlar **Kapat / Esc** düğmesi veya **Esc** ile kapanır.

**Ekran görüntüleri:** `C:\Users\yasink\Desktop\UW_GOREV\sim_tahmin_ss\` klasörüne, sayfa adıyla
kaydet (ör. `E01.png`, `L1.png`, `L2.png`, `L4.png`). Klasör yoksa oluştur. Sorun olan sayfada
notuna "çöktü/takıldı" yaz; görüntü zorunlu değil, cevap şablonu asıl kanıttır.

## Sıralı adımlar (2 dakika)

1. **Ana menü (E01–E12):** Sırayla E01 → E12'ye gir. Her ekranda **OYUNDA GORULEN** satırını
   ve **NEYI GOZLE**'yi oku, **Kapat / Esc** ile menüye dön. (E12'den sonra menüde
   **Haritaya don**'a basıp haritada oyuncu partisinin yanındaki ek ikona bak; dönünce
   **Kamp → V12 sim tahmin deneyleri** ile menüye gel.)
2. **Devam menüsü (E13–E20):** Ana menüde **DEVAMI: E13-E20**'ye gir. E13'ü aç (menünün arka
   planına bak, **Geri** ile dön), E14'te sarı düğmeye bas, E15'te **E15 DENEY SECENEGI**'ne bir
   kez tıkla ve menüye dönüşte seçeneğe bak, E16, E17, E20'yi kapat. **E18 ve E19'u en sonda,
   tek tek dene** (bağlam dışı olabilirler; çökerse hangisi olduğunu not et, oyunu yeniden başlat).
3. **Menü sınırı (L1–L4):** Ana menüde **MENU SINIRI deneyleri**ne gir.
   - **L1:** Aç, kaç seçenek göründüğünü ve en büyük numarayı not et; görünen bir seçeneğe tıkla.
   - **L2:** Aynı şekilde kaç seçenek göründüğünü ve `L2-09 (YANLIS)` görünüyor mu not et; tıkla.
   - **L4:** Bu seçenek doğrudan `menu.town`'u açar (seyahat gerekmez). En altta
     **"V12 MENU SINIRI L4 - menu.town eklentisi..."** seçeneği görünüyor mu ve toplam kaç
     seçenek var, not et. Görünüyorsa tıkla (sınır menüsüne döner); görünmüyorsa yandaki
     Native çıkış seçeneğiyle veya oyunu yeniden başlatıp Kamp'tan devam et.
   - **L3 (en son, ekran boş kalabilir):** Aç; 1 seçenek mi görünüyor yoksa hiç seçenek yok mu
     not et. Hiç seçenek kalmazsa oyunu yeniden başlat (Yeni Oyun → menü); bu da bir sonuçtur.

## Deney listesi: sim tahmini → oyunda neye bakılır

| No | İşlem | Sim tahmini | Oyunda neye bakılır / 1-2 kuralı |
|---|---|---|---|
| E01 | `str_encode_url` [d,~] | Yerinde URL kodlar: harf/rakam `-._~` kalır, boşluk `%20`, diğerleri büyük `%XX` | Girdi `a b/c?d=1&e=2` → çıktı `a%20b%2Fc%3Fd%3D1%26e%3D2` ise 1 |
| E02 | `store_troop_kind_count` [d] | Ana partideki o asker türünü sayar; 3 Acemi eklenince fark 3 | FARK 3 ve sayılar makul ise 1; 0/sabit/tuhaf ise 2 |
| E03 | `dialog_box` [~] | Çağrı kaydedilir; motorun ileti kutusu açması beklenir | Kutu açıldı, metin "DENEY E03: dialog_box metni..." ve başlık "V12 dialog_box basligi" ise 1; açılmadıysa veya yerler tersse 2 + not |
| E04 | `faction_set_name` [~] | Yeni ad yazılır, `store_faction_name` aynı adı okur | Görülen ad `V12 DENEY KRALLIGI` ise 1; eski/bos ise 2 |
| E05 | `party_set_name` [~] | Yeni ad yazılır, `store_party_name` aynı adı okur | Görülen ad `V12 Deneyci Alayi` ise 1; eski/bos ise 2 |
| E06 | `troop_join` [~] | Ana partiye 1 üye eklenir (fark 1) | FARK 1 ise 1; 0/farklıysa 2 + sayıları yaz |
| E07 | `troop_join_as_prisoner` [~] | Ana partinin esir kadrosu +1 (fark 1) | Esir FARK 1 ise 1; 0/farklıysa 2 + sayıları yaz |
| E08 | `party_remove_members_wounded_first` [~] | 2 asker çıkarır, `reg0` = 2 döner, üye farkı 2 | ÇIKAN (reg0) 2 ve FARK 2 ise 1; değilse 2 + değerleri yaz |
| E09 | `troop_raise_attribute` [~] | Kuvvet +1 artar; `store_attribute_level` farkı 1 okur | FARK 1 ise 1; değilse 2 + önce/sonra yaz |
| E10 | `troop_raise_skill` [~] | Ticaret +1 artar; `store_skill_level` farkı 1 okur | FARK 1 ise 1; değilse 2 + önce/sonra yaz |
| E11 | `store_distance_to_party_from_party` [~] | Konumdan mesafe (birim tahmini cm); Praven yanında küçük pozitif değer | 0'dan büyük makul değer ise 1; 0/-1/tuhaf ise 2 + sayıyı yaz |
| E12 | `party_set_extra_icon` [d] | 6 değeri kaydeder, çizmez; haritada ek ikon beklenir | Haritada ana parti yanında/üstünde animasyonlu katır (mule) simgesi varsa 1; yoksa 2 |
| E13 | `set_background_mesh` [~] | Mesh kimliğini kaydeder; menü arka planına çizer | Menü arka planında kamp resmi (`mesh.pic_camp`) görünüyorsa 1; düz koyu kaldıysa 2 |
| E14 | `change_screen_map` [~] | Geçerli ekranı harita yapar | Sarı düğme sonrası dünya haritası açılırsa 1; menüye dönülür/boş kalırsa 2 + not (derleyici uyarısı menüye dönüşü bekliyor) |
| E15 | `disable_menu_option` [~] | Argümansız çağrı sayılır; hedef belirsiz | Tıkladıktan sonra `E15 DENEY SECENEGI` gri/devre dışı kaldıysa 1; normal kaldıysa 2; çökme varsa not |
| E16 | `set_encountered_party` [d,~] | Praven yazılır, `store_encountered_party` aynı partiyi okur | ESLESME `EVET` ise 1; `HAYIR`/çökme ise 2 + not |
| E17 | `troop_set_plural_name` [~] | Yeni çoğul ad yazılır, `str_store_troop_name_plural` aynı adı okur | Görülen ad `V12 Deney Askerleri` ise 1; eski/bos ise 2 |
| E20 | `troop_set_class` [~] | Sınıf alanına 3 yazılır, `troop_get_class` 3 okur | SONRA 3 ise 1; değilse 2 + önce/sonra yaz (tekrar açılışta önce de 3 kalır) |
| E18 | `party_join` [d,~] | Bağlam yok; yalnız çağrı kaydı, kadro değişmez | Üye/esir sayıları aynı ve çökme yoksa 1; değiştiyse/çöktüyse 2 + not. **Bağlam dışı, en sonda dene** |
| E19 | `party_join_as_prisoner` [d,~] | Bağlam yok; yalnız çağrı kaydı, kadro değişmez | Üye/esir sayıları aynı ve çökme yoksa 1; değiştiyse/çöktüyse 2 + not. **En sonda dene** |

## Menü sınırı sayfaları (L17'nin açık soruları)

- **L1 — 17 koşulsuz seçenek:** 17'si de koşulsuz tanımlı. **Bak:** Kaç seçenek görünüyor, en büyük
  numara kaç? (16 sınırı görünür seçenekte geçerliyse yalnız `L1-01`…`L1-16` görünür; 17 de
  görünüyorsa 17 koşulsuz seçenek de çizilebiliyor demektir.) Görünen bir seçeneğe tıkla → sınır menüsü.
- **L2 — 17 koşullu (16 doğru + 1 yanlış):** `L2-01`…`L2-08` doğru, `L2-09` **yanlış (görünmemeli)**,
  `L2-10`…`L2-17` doğru. **Bak:** Kaç seçenek görünüyor? 16 doğru da görünüyorsa yanlış seçenek
  sayılmıyor; 15 veya daha az görünüyorsa koşulu yanlış olan seçenek de sınıra sayılıyor olabilir.
  `L2-09` görünüyorsa koşul yanlış işlenmiş demektir. Görünen bir seçeneğe tıkla → sınır menüsü.
- **L3 — 17 koşullu (1 doğru + 16 yanlış):** `L3-01`…`L3-16` yanlış (görünmemeli), doğru olan
  `L3-17` **en sonda**. **Bak:** 1 seçenek görünüyorsa yanlışlar sayılmıyor; hiç seçenek yoksa
  ilk 16 dolduğu için 17. hiç işlenmiyor demektir. Ekran boş kalırsa oyunu yeniden başlat; bu
  sayfayı **en son** dene.
- **L4 — `extend menu.town` (26 Native + 1 ek):** Bu seçenek doğrudan Native kasaba menüsünü açar.
  **Bak:** (1) Kaç seçenek görünüyor? (2) En altta **"V12 MENU SINIRI L4 - menu.town eklentisi
  (26 Native + 1): bu secenek gorunuyor"** yazısı görünüyor mu? Görünüyorsa tıkla → sınır menüsü
  döner. Görünmüyorsa eklenen seçenek 26+1'de kesilmiş olabilir; kaç Native seçenek göründüğünü
  ve hangi Native seçeneğin en sonda olduğunu not et. (İstersen Praven'e girip kasaba menüsüne
  normal yoldan da bakabilirsin; aynı menüdür.)

## Kopyala-yapıştır cevap şablonu

Aşağıdaki bloğu kopyala, `…` yerlerine gördüğünü yaz (1 = sim tahmini tuttu, 2 = tutmadı).
Ekran görüntülerini `C:\Users\yasink\Desktop\UW_GOREV\sim_tahmin_ss\` klasörüne koy.

```
V12 SIM TAHMIN SONUCLARI
E01 str_encode_url: sim: a%20b%2Fc%3Fd%3D1%26e%3D2 | oyunda: ... | 1/2:
E02 store_troop_kind_count: sim: fark 3 | oyunda: once/sonra/fark ... | 1/2:
E03 dialog_box: sim: ileti kutusu acilir (metin ustte, baslik V12 dialog_box basligi) | oyunda: ... | 1/2:
E04 faction_set_name: sim: V12 DENEY KRALLIGI okunur | oyunda: ... | 1/2:
E05 party_set_name: sim: V12 Deneyci Alayi okunur | oyunda: ... | 1/2:
E06 troop_join: sim: fark 1 uye | oyunda: once/sonra/fark ... | 1/2:
E07 troop_join_as_prisoner: sim: fark 1 esir | oyunda: once/sonra/fark ... | 1/2:
E08 party_remove_members_wounded_first: sim: reg0=2, fark 2 | oyunda: cikan/once/sonra ... | 1/2:
E09 troop_raise_attribute: sim: fark 1 Kuvvet | oyunda: once/sonra ... | 1/2:
E10 troop_raise_skill: sim: fark 1 Ticaret | oyunda: once/sonra ... | 1/2:
E11 store_distance_to_party_from_party: sim: kucuk pozitif mesafe (cm tahmini) | oyunda: sayi ... | 1/2:
E12 party_set_extra_icon: sim: haritada ek animasyonlu katir ikonu | oyunda: ... | 1/2:
E13 set_background_mesh: sim: kamp resmi arka plan | oyunda: ... | 1/2:
E14 change_screen_map: sim: harita acilir (derleyici uyarisi: menuye donebilir) | oyunda: ... | 1/2:
E15 disable_menu_option: sim: yalniz sayac, hedef belirsiz | oyunda: secenek ... | 1/2:
E16 set_encountered_party: sim: ESLESME EVET | oyunda: ... | 1/2:
E17 troop_set_plural_name: sim: V12 Deney Askerleri okunur | oyunda: ... | 1/2:
E20 troop_set_class: sim: sonra 3 | oyunda: once/sonra ... | 1/2:
E18 party_join: sim: kadro degismez, cokme yok | oyunda: ... | 1/2/not:
E19 party_join_as_prisoner: sim: kadro degismez, cokme yok | oyunda: ... | 1/2/not:
L1 (17 kosulsuz): gorunen secenek sayisi: ... en buyuk no: ... | goruntu: L1.png
L2 (17 kosullu, 16 dogru + 1 yanlis): gorunen sayisi: ... L2-09 gorundu mu: ... | goruntu: L2.png
L3 (17 kosullu, 1 dogru + 16 yanlis, dogru en sonda): gorunen sayisi: ... (0 ise bos kaldi mi): ... | goruntu: L3.png
L4 (extend menu.town 26+1): Native gorunen sayisi: ... L4 ek secenegi gorundu mu: ... en son secenek: ... | goruntu: L4.png
COKME/TAKILMA (hangi sayfa, ne oldu):
Ekran goruntuleri: C:\Users\yasink\Desktop\UW_GOREV\sim_tahmin_ss\
```

## Notlar ve risk işaretleri

- **L3** ekranı boş kalabilir (17 koşullu seçeneğin ilk 16'sı yanlış); en son dene, kalırsa
  oyunu yeniden başlat. **L1/L2/L4** güvenlidir.
- **E18/E19** (`party_join`, `party_join_as_prisoner`) argümansız işlemlerdir; Native bunları
  yalnız diyalog/karşılaşma bağlamında çağırır. Menüden çağrıldığında etkisiz kalabilir veya
  (düşük olasılıkla) takılmaya yol açabilir; bu yüzden listenin sonundadır. Çökerse not et.
- **E14**'te derleyici, sunum içinden `screen.map()` çağrısının haritaya değil menüye döneceği
  uyarısını verir (Native hiçbir sunumda `change_screen_map` çağırmıyor). Harita açılmazsa bu,
  `change_screen_map`'in sim tahmininin bu bağlamda tutmadığını gösterir; yine de gözlemini yaz.
- **E03** (`dialog_box`) bir sunum ekranı açıkken çağrılır; kutu açılmazsa veya farklı görünürse
  bunu not et (Native onu diyalog eyleminde çağırıyor). **E13** normal menü arka planıyla
  karşılaştırılır. **E15**'te tıklanan seçeneğin devre dışı kalıp kalmadığı koddan doğrulanmadı.
- **Seçilmeyen düşük güvenli 6 işlem:** `agent_get_time_elapsed_since_removed`,
  `particle_system_emit`, `scene_prop_enable_after_time` (görev/sahne içi), `set_passage_menu`
  (Native menü adı dizesiyle görev dönüşü menüsü; menüde görünür etkisi yok), `set_postfx`
  (belgelenmiş parametresi yok, çökme şüphelisi), `auto_set_meta_mission_at_end_commited`
  (işlevi belirsiz, görünür etkisi yok). Bunlar 2 dakikalık menü turuna uygun olmadığı için
  bu moda alınmadı.
