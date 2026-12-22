# UW Pascal: dilin ve şablonun baştan tasarımı

> Durum: geçerli tasarım (2026-12-21, sahibi onayladı: "c olabilir ama pascal gibi olsun", "kararları sen ver").
> Yerini aldığı yazım: `native_text = 3` (süslü parantezli yazı). O yazı derleyicinin iç ara biçimi olarak kalır, modcu görmez.

## 1. Amaç

12 yaşında biri okuyup yazabilsin, oyunda değiştirilebilen **her şeye** ulaşabilsin. Native'in tamamı bu dille durur;
aynı dille sıfırdan, Native'e hiç benzemeyen bir mod da (ör. takım tabanlı bir nişancı) yazılır.

**Olmayacaklar:** derleyicide mekaniğe özgü kelime; "kolay ama kilitli" kutu; Module System bilgisi isteyen satır;
sessizce yanlış çalışan ekleme. **Dışarıda:** 3B model, animasyon ve sahne çizimi; `.exe`'ye gömülü davranış.

## 2. Dilin kuralları

```pascal
kingdom MyLand;
begin
  name  := 'My Land';
  color := blue;
  arms  := 'my_arms.png';
  king  := MyCaptain;
  towns := [Praven, Suno];
end;

procedure PayGuards(town: Town; amount: integer);
var
  guard: Troop;
begin
  for guard in town.guards do
    guard.gold := guard.gold + amount;
end;
```

1. **Tırnak içi ekrandaki yazıdır, tırnaksız ad oyundaki bir şeydir.** `'Harlaus'` yazı, `Harlaus` kişinin kendisi.
2. Dosya kartlardan (`tür Ad; begin … end;`) ve `procedure`/`function`'lardan oluşur. Dosya ve klasör düzeni serbesttir.
3. Değer vermek hep `:=`; eşit mi `=`, farklı mı `<>`. `=` ile değer vermek hata, doğrusu söylenir.
4. Büyük harfle başlayan ad oyundaki bir şey ya da yordamdır (`KingHarlaus`), küçük harfle başlayan özellik ya da
   değişkendir (`talkTroop`). Alt çizgi fark etmez: `king_harlaus` da kabul edilir.
5. `begin … end` tek satırda gerekmez (Pascal'daki gibi). `else`'ten önce `;` Pascal'da hatadır, burada **kabul edilir**.
6. Karşılaştırma `and`/`or`'dan önce gelir: `if gold >= 5 and hour < 6 then` parantezsiz doğrudur (Pascal'dan bilerek ayrılır).
7. Metin `'…'` ya da `"…"`. İçinde tırnak iki kez yazılır. Metnin içine değer `{gold}` ile girer.
   Süslü ayraçta her değer yazılabilir: `{warehousePrice * 2}`, `{gold div 2}`, `{Praven[slotGrip]}`, `{Pay(5)}`; bir şeyin
   kendisi adıyla görünür (`{Praven}` = `{Praven.name}`). Seçeneğin yazısı da öyledir; değeri `when`'den hemen sonra
   hesaplanır. Önünde kod çalışmayan yazıda (görev adı, `string`) yalnız sabitler olur. Çözülemeyen ad derleme hatasıdır;
   oyunun kendi işaretleri (`{playername}`, `{sir/madam}`, `{!}`) olduğu gibi kalır.
8. Yorum `// …`, `(* … *)`. `{ … }` yorum değildir; metinlerdeki `{gold}` ile karışmasın diye.
9. Bir ad iki şeye uyuyorsa ve yerinden anlaşılmıyorsa tür öne yazılır: `Scene.Praven`. UW söyler, tahmin etmez.
10. Yazmaç (`reg0`, `s4`, `pos1`), slot numarası, sabit nokta çarpanı, kayıt sırası ve bit bayrağı dilde yoktur.
    Motorun kendisinin okuduğu tek tük yazmaç `result`, `answer` gibi adla görünür.

Denetim: `if … then … else`, `case … of`, `for x in liste do`, `for i := 1 to 10 do` (`downto`), `while … do`,
`repeat … until`, `continue`, `break`, `exit`, `inc`, `dec` (`pascal/loops.rs` oyunda olan döngülere çevirir). Olaylar: `on <olay> do`, `every 3 seconds do`;
ikisi de `do`'dan sonra, `begin`'den önce `var` alır. Yordam çağrısında değerlerin sayısı ve belli olan türü denetlenir.
`var` ile yazılan bir değişken her yolda değer almıyorsa 0'dan (yazı boştan) başlar.
`for place in [Praven, Suno] do` yazdığın şeylerin üzerinden geçer; liste ad da alır: `const ports = [Praven, Suno];`. Süre haritada saat/gün (`every 7 days do`), sahnede saniye/dakikadır. Bir askerin altını, özellikleri, becerileri ve silah ustalığı
kartındaki adıyla okunur ve değişir: `Player.gold := 500;`, `inc(Player.strength);`, `if someone.riding > 3 then`.

### Nesnenin arkasına yazılan fonksiyon ve `return`

- İlk değeri bir oyun nesnesi olan her `procedure`/`function` o nesnenin arkasına yazılabilir: `Heal(Player, 50)` = `Player.heal(50)`, `Price(Praven)` = `Praven.price`
  (metinde `{Praven.price}`). Adın sonundaki tür düşebilir: `CarryLetter.start(elder)` = `StartQuest(CarryLetter, elder)`. Oyunun o ada kendi kelimesi varsa
  kelime kazanır (`quest.succeed` ham işlemdir, günlük notunu yazan `SucceedQuest` değil). `end` ayrılmış kelimedir: `CarryLetter.endQuest`. Kod: `native/read/own.rs` `as_script`.
- `return x` fonksiyonu nerede durursa dursun bitirir; değersiz `return;` = `exit;`. Kod: `pascal/loops.rs` `returns`.

### Hata mesajları (`pascal/hints.rs`)

- `foreign`: başka dillerin yazımı (`&&`, `x++`, `elsif`, `def`) okunur okunmaz, ne yazılacağıyla söylenir. `runs_on`: `;` eksiği doğru satırda.
- `told`: her mesaj `Extended::said` üzerinden geçer; içindeki iç adlar (`swadian_fotman`) modcunun satırındaki yazımıyla ve en yakın adla söylenir. Yeni mesaj yazarken iç adı
  ters tırnağa almak yeter.
- Başlangıç değeri (`var x: integer := 5;`) aynı satırda `extend procedure GameStart` olur (`pascal/fields.rs`): eski kayıtlı oyunda işlemez, değişken orada 0'dır.

### Ekranlar (`pascal/screens.rs`; oyunda denenmedi)

```pascal
screen Bank;
begin
  on open do CountMoney;
  label 'Purse: {Player.gold}' size 2;               // yeri yazılmayan parçalar alt alta dizilir
  slider share from 0 to 100;                         // sürüklenince share değişir
  checkbox saved 'Leave it here' at (420, 560);
  choice mood of 'Calm', 'Angry';
  list town in towns when town.stake > 0 at (120, 120) size (760, 400) do
  begin
    label '{town.name}';
    link 'Take out' at 440 color green do TakeOut(town);
  end;
  button 'Done' at (500, 50) do close;
end;
```

`Bank.start;` açar, `close;` ya da Escape kapatır (`escape := false;` kapatmaz). Parçalar: `label button link image portrait slider number bar checkbox choice edit list`.
Ekler: `at size width height color tip left when do`; ekran 1000 x 750 birim, sol alt köşe (0, 0). `when` tutmayan parça görünmez. Ayrıca `every 2 seconds do`,
`background := PicCamp;`. `hud Clock;` aynı biçimde, oyunun üstünde durur ve tıklanmaz. Bir ekranda en çok bir `list`. Yazılanlar 250 ms'de bir tazelenir.
Üretilen olağan `presentation` kaydıdır; `uw play` onu satır satır gösterir (`put 1 50`, düğmeye numarasıyla basılır).

### Kendi alanların ve listelerin

```pascal
const most = 5;

record Town;                       // her şehirde bunlar da var
  warehouse: integer;
  keeper: Troop;
  open: boolean;
  stock: array[1..most] of integer;
end;

var                                // yordam dışında: modun kendi değişkenleri
  prices: array[1..20] of integer;
  route: array[0..9] of Town;
  lastTown: Town;

procedure Restock(place: Town);
begin
  place.warehouse := 3;
  for i := 1 to most do place.stock[i] += i;
  if place.keeper = none then place.keeper := KingHarlaus;
  message('{place.name}: {place.stock[2]}, {place.keeper.name}, {prices[3]}');
  route[0] := place;
end;
```

- `record` alabilenler: `Troop`, `Party`, `Faction`, `Item`, `Quest`, `Scene`, `PartyTemplate`, `Agent` ve dar adları (`Town`, `Castle`,
  `Village`, `Lord`, `Companion`, `Kingdom` …). Motor için şehir, kale ve köy aynı şeydir (parti): `record Town` alanı
  bir köye de yazılabilir; iki `record`'da aynı ad aynı türdeyse tek alandır, türü ayrıysa hatadır. Oyunun kendi alanının adı
  (`lord`) alınamaz. `Agent` alanı yalnız o savaş boyunca yaşar; gerisi kayıtla saklanır.
- Tür: `integer`, `boolean` ya da oyundaki bir şey. Yazı ve kesirli sayı tutulmaz.
- Hepsi 0, `false` ya da boş başlar. **Boş, `none`'dır**: `if place.keeper = none then`, `place.keeper := none;`. `if place.keeper then` dolu
  mu diye sorar. Değer olarak `none` -1'dir; oyunun kendi alanlarında boş bazen -1, bazen 0'dır. (Motorda 0 oyuncunun
  kendisi de demek olduğundan alan, şeyin numarasını bir fazlasıyla saklar; ham slota bakan bunu bilmeli.)
- Sabit bir yer listenin dışındaysa derleme hatasıdır. Yer bir değişkendense **denetlenmez**: dışına yazmak başka bir alanı bozabilir,
  dışından okumak anlamsız sayı verir.
- Numaralar `fields.lock` dosyasındadır, `uw build` yazar; oyunun, açılan modun ve projedeki sayıların uzağından seçilir. Alan eklemek, silmek,
  sırasını değiştirmek ötekileri oynatmaz; silinen alanın yeri ayrılı kalır. Adı ya da türü değişen alan yeni alandır (0'dan
  başlar). Liste yerinde uzar; arkası doluysa `uw build` kaydın bozulacağını söyler ve `--save-break-ok` ister.
- Modun kendi değişkenleri oyuncunun (0 numaralı asker) boş slotlarındadır: yeni kayıt eklenmediği için eski kayıtlar bozulmaz. Adları
  oyunun kodundaki bir değişkenle aynı olamaz (`total`, `gold`); olursa söylenir.
- Derlenen modülün yanındaki `uw_fields.txt` bu yerleri söyler: `uw new --from a --with b` iki modun alanlarını onunla ayırır.

**Benzeri** (`extend.rs` `next_like`, `copied`): `troop RedGuard like SwadianFootman;` o kartın aynısıdır, altında yazılanlar `extend` gibi üstüne gelir. Zincir olur
(`RedCaptain like RedGuard`). Oyunun kartına `extend` ile eklenen de kopyalanır; kendi benzer kartına eklenen (`extend troop RedGuard`), ona benzeyene geçmez.
Şehir, kale, krallık gibi kendi kendini tamamlayan kartlarda yazılmaz.

**Eşya** (`kit-meta/records/items.toml`): `capabilities` içindeki toplu adlar kitin `itc_*` sabitleridir (`longsword`, `scimitar`, `staff`; `sets`), hasar türü
`cut`/`pierce`/`blunt` (`names`), ağırlık `kilos` (`unit`; kit çeyrek kilo tutar). Kitin can alanı 16, hasar ondan 10 bit sonra başlar: silahta can
yalnız hasarın kopyasıdır, gösterilmez (`repeats`).

**Kart türü tablodur** (`uw_core/src/pascal/rows.rs`): `Trouble.count`, `Trouble[n]`, `Trouble[n].cost`, `Self.number`. Numara 1'den başlar, dosya
sırasıyladır; kart eklenince kayabilir, kayıtlı oyunda numara saklama. Sorulan her alan için bir fonksiyon üretilir (`TroubleCost`), sorulmayan için hiçbir şey.

## 3. Sessiz bağlar

`py/silent_links.py` kitte 5.684 yer saydı. İnsan tek tek ezberleyemez, yama da bitmez; ama hepsi beş kalıba girer.
Derleyici kalıbı bilir, hangi şeyin hangi bağı olduğunu **bağ kitabı** (veri) söyler.

| Kalıp | Native'de | Kartta |
|---|---|---|
| **Grup** | `kingdoms_begin..kingdoms_end` arası | kart türü; yeni kayıt grubun içine yerleştirilir |
| **Koşut liste** | `pic_arms_swadian + krallığın sırası` | özellik (`arms`); koşut listeye aynı sıradan kayıt eklenir |
| **Başlangıç değeri** | `game_start` içinde `faction.swadia.banner = …` | özellik (`banner`); satır karta taşınır |
| **Ters bağ** | `praven` içinde "sahibi swadia" | iki uçtan da yazılır: `towns := […]` |
| **Ad zinciri** | `if k = swadia … else if k = vaegirs …` | özellik; zincire yeni kol eklenir |

- Kimse bir şey eklemezse bu kalıplar Native'i **bayt bayt** aynı üretir; kart yalnız gösterme ve ekleme biçimidir.
- Kart türü derleyiciye gömülü değildir: kitap veridir (`kit-meta/links.toml`), kod (`project/cards.rs`) yalnız kalıpları
  bilir. Modcunun kendi kart türünü yazması (ör. `weaponSkin`) sonraki iştir. Perspektif Anayasası böyle korunur.
- (Yapılacak) Kitapta olmayan bağ sessiz kalmaz: bir gruba kayıt eklenince karşılığı bilinmeyen her bağ, yeriyle birlikte uyarı olur.
- Native'in yer sınırları (ör. krallık başına 10'luk slot dizileri) aşılınca derleme durur, sınır adıyla söylenir.

## 4. Motorun kendi beklentileri

- Sırasıyla aranan 61 kayıt (`kit-meta/hardwired.toml`) ve adıyla aranan 49 `game_*` betiği yerinde tutulur.
- `mb_warband.exe` içinde adıyla aranan resim ve malzemeler (164'ü `CommonRes`'te bulundu: `main_menu_nord`, `ui_options_bg`,
  `conversation_window`, `party_window_b`…) `game` kartının özellikleri olur; aynı adlı kaynak mod klasörüne konur.
- `module.ini` (95 ayar + `.exe`'de olup dosyada geçmeyen 41 aday, ör. `battle_size_max`, `starting_year`), `game_variables.txt`
  (1.336 ekran ölçüsü) ve `Data/*.txt` aynı `game` kartından, adıyla ve açıklamasıyla yazılır.
- Oyunda denenmeyen her madde "denenmedi" işareti taşır; kesinmiş gibi yazılmaz.

## 5. Resim, ayar ve kartlar (yazıldı, oyunda denenmedi)

- `arms := 'my_arms.png'`, `game.backgroundMesh := 'camp.png'`: UW dokuyu, malzemeyi ve düzlemi üretir (`uw_pictures.brf`),
  `module.ini`'ye ekler. `assets/Textures/pic_camp.png` oyunun aynı adlı resminin yerine geçer.
- `game.uw` içindeki `game` kartı: `mainMenu`, `loadingScreen`, `launcher` resimleri ve `module.ini`'nin bütün ayarları
  (`kit-meta/settings.txt`).
- Kart türleri `kit-meta/links.toml`'dadır. `usual` yazılmayan alanın olağan değeri, `counted` oyunun kodunda duran liste
  uzunluğudur (yoldaşlar için `16`). `town`, `castle`, `village` kendi sahnelerini, dükkâncılarını ve sahibini getirir;
  `companion` söylediği 40 yazıyı, kimi sevip kiminle kavga ettiğini tek kartta tutar.
- `kit-meta/names.txt`: oyunun ekranda ad vermediği kayıtların bizdeki adı (`SwadianCulture`).
- (Yapılacak) `face := like Harlaus;` ya da oyunun yüz ekranından yapıştırılan kod.

## 6. Sıfırdan mod

Sahibi 2026-12-22'de `--empty`'yi ve takım nişancısı örneğini bıraktı: hedef olağan `uw new` projesidir.

## 7. Derleyicinin katmanları

```
*.uw (Pascal) ─ okuyucu ─> ağaç ─ bağ kitabı ─> kayıtlar + kod ağacı ─ var olan arka uç ─> oyun dosyaları
Native (kit / kurulu modül) ─ var olan döküm ─> ağaç ─ ad ve bağ kitabı ─> *.uw (Pascal)
```

- Kod ağacı `uw_core::native::syntax`; kanıtlı arka uç (`native/read.rs`, `records/form.rs`) aynen kullanılır.
- Yerleştirme kayıt sırasını kaydırır: sıra kayan tabloya sayı ile verilmiş her gönderme adla tutulup en sonda numaralanır.
- Ad ve bağ kitabı repodadır; Native'in metni **asla** repoya girmez, `uw new` onu modcunun bilgisayarında üretir.

## 8. Doğrulama

1. Native → Pascal → oyun dosyası: 32 dosya eskisiyle bayt bayt aynı (bilerek değiştirilen mantık ayrı listelenir).
2. Her kart türü için "bir tane daha ekle" sınavı: bağların her biri yeni kayıtta dolu olmalı.
3. Kapsam: 5.684 yerin her biri ya bir özelliğe bağlı, ya "oyunun kuralı" diye gerekçeli; açıkta kalan 0.
4. Okunabilirlik: dili görmemiş modele okut-yazdır sınavı; yazmaç, slot numarası, `field_N` sayısı 0.
5. Motora dayanan her iddia sahibinin oyun denemesiyle kesinleşir (`CHECKUP.md`).

## 9. Uygulama planı

| Durak | İş | Biter |
|---|---|---|
| P1 | Pascal okuyucu/yazıcı: kod ve kayıt; Native'in 4.996 dosyası gidiş-dönüş | hepsi aynı ağaca döner |
| P2 | Çıplak adlar, `KingHarlaus` yazımı, ad kitabı | öneksiz yazı, çakışma 0 |
| P3 | Grup içine yerleştirme, numaraların sonda konması | yeni krallık `kingdoms` içinde |
| P4 | Bağ kitabı + krallık kartı uçtan uca | "bir krallık daha" sınavı; **sahibi oyunda dener** |
| P5 | Resim, yüz, ana menü, `game` kartı | sahibi oyunda dener |
| P6 | Kalan kart türleri (kişi, şehir, asker, eşya, parti, görev, savaş, ekran) | kapsamda açık 0 |
| P7 | (bırakıldı, 2026-12-22) `--empty` ve takım nişancısı | |
| P8 | Başka modların okunaklı dökümü | kurulu bir mod açılır, aynı derlenir |
| P9 | Editör, hata metinleri, belgeler; eski yazının silinmesi | tek dil kalır |
