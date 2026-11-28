# Çekirdek Dil Meclisi: karar (2026-11-28, KOD TURUNCU)

> Gündem: [GUNDEM.md](GUNDEM.md). Usul: tek tur, dört koltuk (Mimar, Kanıtçı, Modcu avukatı, Ölçümcü), moderatör Claude.
> Sahibinin bu oturumdaki sözü **girdi** olarak alındı, nihai karar olarak değil: "`mission.agents`, `troop.agent`,
> `player.agent` diye bir sürü şey oluyor; sade ama güçlü, çok yönlü olmalı: her şeyi kapsayamayız, bu yüzden her
> şeyi *kapsatırız*."

## P0. Kapsatma ilkesi (bütün soruların üstünde)

Dil, her bağlam için ayrı kelime vermez; az sayıda genel kural verir. Kitin her tablosuna ve motorun her nesnesine
**aynı** kurallarla ulaşılır. Yeni bir yapı önerisi şu soruyu geçmeden kabul edilmez: *"Bunu N özel kelime yerine
tek bir genel kural karşılıyor mu?"*

- **Kanıtçı:** kitin döngü işlemleri yalnız altı tane (`header_operations.py`: `try_for_range`, `try_for_range_backwards`,
  `try_for_parties`, `try_for_agents`, `try_for_prop_instances`, `try_for_players`). Ayrıca her kit tablosunun
  kayıt sayısı atlasta derleme anında bilinir. Yani "bir türün bütün nesneleri" kuralı kitin kendisinden çıkar;
  kelime uydurmaya gerek yoktur.
- **Modcu avukatı:** `mission.agents`, `scene.agents`, `team.agents` gibi kelimeler her yeni bağlamda yeniden
  öğrenilir. "Tür adı = o türün bütün nesneleri, süzgeç `where` ile" kuralı bir kez öğrenilir.

## S3 (köke alındı). Türlü değerler ve tek nesne modeli

Bugünkü derleyici bir değerin ne olduğunu **yazıdan** tahmin ediyor: `player.agent.speed` çalışıyor çünkü yolda
`agent` kelimesi geçiyor. Bu yüzden döngü değişkeni (`a.speed`) ve fonksiyon parametresi hiçbir özelliğe ulaşamıyor,
her bağlam kendi kelimesini istiyor. Karar:

- **Her değerin bir türü vardır:** sayı, metin, doğru/yanlış ya da bir **nesne türü**. Nesne türü, atlas tablosunun
  tekili (`troop`, `party`, `item`, `faction`, `scene`…) ya da kit işlemlerinin öznesidir (`agent`, `prop_instance`,
  `player`). Özellik ve alan çözümü değerin **türüne** göre yapılır, yazıdaki kelimeye göre değil.
- Türü taşıyanlar: kit nesneleri (`party.town_6` → party), `for` değişkeni, açık yazımlı parametre
  (`fn heal(a: agent)`), ve türü belli bir değerden kurulan `let`.
- **`player` tek nesnedir (seçenek C):** kahraman; yönleri birlik (`trp_player`), ana parti (`p_main_party`) ve
  görevdeki bedendir. `player.stamina` alanı yalnız `agent`ta varsa beden, `player.gold` yalnız `troop`ta varsa birliktir.
  İki yönde aynı ad varsa derleme hatası ve öneri; açık yön (`player.agent.x`) kaçış yolu olarak kalır.
  Kitin `player_*` işlemleri (çok oyunculu oyuncu) `player` türündeki değerlerde çalışır (`for p in player { p.gold }`).
  *Uygulama dilim 2'de; çakışma listesi önce ölçülür.*

## Koleksiyonlar (S1'in döngü yanı)

- **Tek kural:** bir tür adı, o türün bütün nesneleridir. `for a in agent`, `for p in party`, `for t in troop`,
  `for i in item`, `for p in prop_instance`. Süzgeç her zaman `where`: `for a in agent where a.is_alive { … }`.
- Motor nesneleri (agent, party, player, prop_instance) kitin `try_for_*` işlemiyle gezilir; işlemin isteğe bağlı
  parametreleri çağrı gibi yazılır (`for p in prop_instance(scene_prop.x)`). Kit tabloları (troop, item, faction…)
  atlastaki kayıt sayısıyla `try_for_range` üzerinden gezilir. Eşleme elle değil, kitten çıkarılır (`try_for_<çoğul>`).
- Sayı aralığı: `for i in 0..10` (üst sınır dahil değil). Eski `(lo, hi)` biçimi geçerli kalır.
- **Reddedilen:** `mission.agents`, `troop.agents` gibi bağlama özel koleksiyon kelimeleri.
- İlişki koleksiyonları (partideki askerler, birliğin envanteri) aynı `for x in <ifade>` biçimiyle gelir; kitin
  "kaç tane + i'inci" işlem ikilisinden çıkarılır. Dilim 4.

## S1. Bellek modeli: seçenek C

Global liste derleyicinin ayırdığı gizli depoda, nesneye bağlı liste o nesnenin ardışık slotlarında (`slots.lock`
ile kayıt uyumu). Kapasite sabittir ve yazılır (`var scores: list[16]`); uzunluk ayrı slot. Liste içinde liste ve
`record` dilim 3'ten sonra. **Kanıtçı:** açık kaynak modlar bunu sahte troop slotlarıyla elle yapıyor; derleyici
aynı şeyi gizli yapar.

## S2. Türler

Çıkarım varsayılan; açık yazım isteğe bağlı ve aynı sözdizimiyle (`a: agent`, `var name: text`). Metin değişkeni
(oturumluk yazmaç ya da kalıcı depo) dilim 5'te karara bağlanır; o güne kadar metin yalnız gösterilir.

## S4. Canlı değer

Kabul: `var` saklanan kopyadır, üst düzey `let` her okunuşta yeniden hesaplanan addır. Dilim 2 ile birlikte.

## S5. Veriden kurulan ekran

Presentation overlay'leri ve `for` ile. Hesap makinesi sınavından önce, dilim 5.

## S6. Sıra ve kabul testleri

| Dilim | İş | Kabul |
|---|---|---|
| 1 (bu oturum) | Türlü değerler, tür üzerinden `for`, `a..b` aralığı, parametre türü | `for a in agent where a.is_alive` derlenir; `a.hit_points` gibi her `agent` sözcüğü döngü değişkeninde çalışır; Alex'te bir sınav dosyası derlenir |
| 2 | `player` tek nesne, canlı `let` | `player.stamina`, `player.gold` derlenir; çakışma hatası öneri verir |
| 3 | Liste (S1) | sıralama sınavı: 10 sayıyı sırala, göster |
| 4 | İlişki koleksiyonları | envanter sınavı: partideki askerler ve sayıları |
| 5 | Metin değişkeni, veriden ekran | hesap makinesi sınavı |
| 6 | Kayıt, ızgara | mini tablo programı |

**Güncelleme (2026-11-28 akşam, sahibinin sınavları):** dilim 1'den sonraki sıra `docs/ROADMAP.md` > D5'te:
bellek → genel ekran + olay → metin değeri → bütün motor olayları → tek nesne + sonuç türleri; büyük sınav "menüde Excel".
Kararların içeriği değişmedi, yalnız sıra. Ayrı meclis gerekmedi: sorular bu kararla zaten cevaplı.

Her dilim derlenir, test edilir ve oyunda denenecekler `docs/CHECKUP.md`'ye yazılır. Bu karar `docs/meclis/maden/KARAR.md`
D5 sırasını günceller: koleksiyon döngüleri bağlama özel değil, tür üzerinden.
