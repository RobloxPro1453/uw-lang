# Pilot iskelet (`examples/pilot`) — N1, SAL-E10

Sahibinin hikâyesinin ilk diliminin **iskeleti**: köy → oduncu genç → avcı baba →
kraliyet muhafızları → veda (ROADMAP N-K1 / oyun sınavı N-1 sırası). Dolu bir mod
değil; menü + diyalog + akışın (`flow`) uçtan uca çalıştığını gösteren, yalnız UW
ile yazılmış bir dikey dilim taslağı. Derleyiciye dokunulmadı; bu klasörün dışında
hiçbir dosya değişmedi.

## Dosyalar

| Dosya | Ne yapar |
|---|---|
| `main.uw` | Yaratmasız başlangıç (party_ai/merchant emsali): stat+eşya, oyuncuyu babanın köyünün (`party.village_1`) yanına koyar. |
| `features/story.uw` | Dilim: köy menüsü girişi, üç kişinin sahneye konması, kamera + konuşma + seçim + yay hediyesi akışı, kamp durum menüsü. |
| `features/talk.uw` | Konuşma kutusu (farewell `vn` emsalinin genelleştirilmişi): portre + satır + bir/iki düğme; akış `wait until not talk.open` ile bekler. |

## Akış (N-1 sırası → kodda yeri)

1. **Köy ekranı** — `story.uw`: `extend menu.village`, seçenek yalnız `party.village_1`'de ve veda edilmediyse görünür.
2. **Oduncu genç konuşur** — akışın 1. aşaması: kamera gence döner, konuşma kutusu.
3. **Avcı baba** — 2. aşama: kamera babaya, iki düğmeli konuşma; ikinci düğme seçilirse babanın "yerim burası" satırı (farewell dalı).
4. **Kraliyet muhafızları** — 3. aşama: kamera yüzbaşıya, haber satırı + yüzbaşının konuşması. (Gerçek "geliş" yok; bkz. K3.)
5. **Veda** — 4. aşama: kamera babaya döner, veda satırı, `item.hunting_bow` envantere, `said_goodbye` kalıcı olur, kamera serbest bırakılır.

Kamp menüsünde ayrıca **"Köy hikâyesi durumu"** seçeneği var (party_ai emsali):
o anki aşamayı ve vedanın bitip bitmediğini gösterir.

## Derleme ve deneme

```
uw build examples/pilot
```

Sonra launcher'da bu modülü seçip **yeni oyun** aç: oyuncu babanın köyünün yanında
başlar. Köye gir, köy menüsünden **"Babayı görmeye git"** seçeneğine bas. Sahne
ortasında Tab ile çıkmak ya da babanın ölmesi akışı iptal eder; sahne baştan
oynanabilir. Veda tamamlanınca seçenek köy menüsünden kalkar.

## Bilinen boşluklar (K maddeleri)

Bunlar "çalışıyor" sayılmaz; her biri ya varsayım ya da eksik dil/motor desteği.
Oyunda denenmeden hiçbiri kanıtlanmış değildir.

- **K1 — Diyalog "kelimesi" yok.** Sahne içi sinematik konuşma, dilde hazır bir
  diyalog yapısıyla değil; ekran + portre + düğmeler + `wait until not talk.open`
  kalıbıyla yazıldı (farewell `vn` emsali). Native'in `talk`/`reply` diyalog
  kayıtları dilde var (golden `dialog_talk_reply`) ama bunlar, NPC'ye yaklaşıp
  konuşunca açılan konuşma-sistemi durumları; kamera/akışla sıralı sahne
  konuşmasıyla birleşimi denenmedi.
- **K2 — Ziyaretçi giriş numaraları varsayım.** Baba için 12, genç için 11, yüzbaşı
  için 13 yazıldı. 11, farewell sınavının `village_1` için kullandığı numara
  (oyunda hâlâ `[DENEY GEREK]`, CHECKUP "Veda sahnesi" maddesi 2); 12 ve 13 onun
  devamı sayıldı, kanıtı yok. Kişi sahnede çıkmazsa ilk şüpheli bunlar. Akış,
  kişi bulunamazsa ekrana bunu yazıyor.
- **K3 — Muhafızlar (ve genç) yürüyerek gelmiyor.** Üçü de sahne yüklenirken
  ziyaretçi olarak konuyor; "geliş" kamera dönüşü + haber satırıyla temsil
  ediliyor. Sahne içinde yürüme/waypoint ile giriş ve varış beklemesi için
  denenmiş bir UW kalıbı yok (haritada parti gönderme kalıbı party_ai'da var,
  sahne içi karşılığı yok).
- **K4 — Kaydet/yükle ortasında akış baştan başlar.** `said_goodbye` yalnız en
  sonda yazıldığı için veda ortasında kaydedip yüklemek sahneyi yeniden oynatır.
  Bu, N3'ün beklenen davranışı ("baştan oynar") ama oyunda henüz denenmedi.
- **K5 — Kamera yalnız sabit ofsetle bakıyor.** Konuşanın konumundan aynı
  ofsetle (farewell emsali); bakış noktası/hedef sistemi, yumuşak geçiş eğrileri
  ve geri dönüşün seçimi yok.
- **K6 — Kişiler ve sözler yer tutucu.** İsimler (Aras, Korhan, Yüzbaşı), sözler
  ve base askerlerden kopya teçhizat sahibinin kendi yazımında (N2) değişecek.
  Babanın avcı görünümü (yay/deri) sahne teçhizatı olarak henüz tanımlı değil;
  yay yalnız hediye olarak envantere giriyor.
- **K7 — İptal yalnız babayı izliyor.** Farewell emsali gibi yalnız babanın
  ölümü akışı iptal ediyor; genç/yüzbaşı ölürse akış kamera hedefini bulamayabilir.
- **K8 — Köy başlangıcı denenmedi.** `player.relocate_near_party(party.village_1, 1)`
  kalıbı party_ai/merchant'ta kasaba (`party.town_6`) ile kanıtlı desen; köy
  partisiyle aynı işlem ama oyun davranışı `[DENEY GEREK]`.

## Sonraki adımlar (bu iskeletin dışında)

- N2: sözler ve kişi tanımları sahibinin yazımıyla dolacak; çıkan her eksik dilde
  mi araçta mı öğretişte mi diye sınıflanacak (ROADMAP N).
- N3: tam akış + kaydet/yükle oyunda (yukarıdaki K2, K4, K8'in deneyi bu).
