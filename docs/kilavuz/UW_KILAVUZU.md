# UW Kullanıcı Kılavuzu (`CORE-v0`)

> **Durum:** bugünkü derleyicinin (CORE-v0) kılavuzu. v1 yazımı `docs/meclis/v2/DIL_V1.md`; kısa yazımlar (`menu`, `talk`, `extend`, `ui.*`) v1'de kalkar (§19). Bilinen kayıt hatası: liste ve nesne alanı Native'le çakışabilir (K1–K3), ROADMAP A0'a kadar önemli kayıtlarla deneme yapmayın.

> **Bu belge yalnız bugün çalışan özellikleri anlatır.** Dil çekirdeğinin teknik tanımı: [docs/dil/CORE-v0.md](../dil/CORE-v0.md). Klasik (`mod <ad>` satırıyla başlayan eski v1) dosyalar için arşiv kılavuzu: [docs/arsiv/kilavuz-yon1-yon2/UW_KILAVUZU.md](../arsiv/kilavuz-yon1-yon2/UW_KILAVUZU.md).

---

## 1. UW Nedir? (Assembly → Python Mantığı)

Mount & Blade: Warband'ın resmî **Module System 1.171** kiti, işlemci dili (**Assembly**) gibidir: bir sayıyı bölmek, ekrana küçük bir çubuk çizmek ya da bir askere yeni bir özellik eklemek için bile numaralı yazmaçlar (`reg0`, `s1`, `pos1`), elle tutulan slot sayıları (`slot_agent_... = 47`), sabit nokta çarpanları (`×1000`) ve düşük seviyeli demetler yazmanız gerekir.

**UW ise Warband'ın Python'udur:**
- İçinde hazır "koşma", "gizlilik" veya "dayanıklılık" paketi yoktur; onun yerine **temiz, genel amaçlı programlama yapı taşları** (`var`, `let`, `const`, `fn`, `if/else`, `for`, `while`, `every`, `after`, `on`, `ui.*`) ve oyunun kendi kelimelerini (`agent`, `troop`, `party`, `scene`, `menu`, `faction`...) sunar.
- Aklınıza gelen herhangi bir mekaniği Module System bilmeden 20–30 satırda kendiniz yazarsınız; slot numaralarını kilitlemeyi (`slots.lock`), tek kare/saat tetiğinde birleştirmeyi ve kitle derleyip oyuna kurmayı UW otomatik yapar.

---

## 2. Proje Yapısı

Yeni bir UW çekirdek modu başlatmanın tek yolu:

```powershell
uw create benim_modum
cd benim_modum
uw check
uw build
```

`uw create benim_modum` temiz bir çekirdek mod klasörü (`main.uw` + `features/`) açar:

```
benim_modum/
├── main.uw              # Oyunun genel akışı, başlangıç kuralları
├── slots.lock           # Derleyicinin ürettiği slot kilidi (kayıtlı oyunları korur, silmeyin)
└── features/
    ├── stamina.uw       # Her özellik kendi dosyasında, kendi ad alanında yaşar
    └── sprint.uw
```

*(Tüm Native kayıt tablolarını metin olarak dışa aktarmak istersen bunun komutu `uw new <klasör> --from native`'dir; o komut `uw.lock` kullanan ayrı bir tam-tablo dışa aktarımı oluşturur, çekirdek `main.uw` kodları onun içine yazılmaz.)*

Derleyip oyuna kurmak için:

```powershell
uw build benim_modum
```

Warband klasörüne kurmadan yalnız derlemeyi sınamak için `uw build benim_modum --no-install` kullanılır.

### Dosyalar, klasörler ve import

**Dosyalar her yerde olabilir.** UW tek bir klasör düzeni dayatmaz: `main.uw` projenin girişidir; onun yanında ya da
proje içindeki herhangi bir klasörde (ör. `lib/`, `sistemler/`, `a/b/c/`) istediğin kadar `.uw` dosyası tutabilirsin.
`uw create` yeni projeye yalnız başlangıç için `main.uw` + `features/` açar; sonradan dosyaları dilediğin gibi
düzenleyebilirsin. Tarama gizli klasörleri, `target`, `node_modules`, kök `std/` klasörünü ve içinde kendi `main.uw`'su
olan alt projeleri atlar. Bir dosyanın adı (uzantısız) projede tekilse özellik adı odur
(`features/sistemler/stamina.uw` → `stamina`). Aynı adlı dosyalar farklı klasörlerde durabilir; bunların özellik adı
yolundan türetilir (`ozellikler/stamina.uw` → `ozellikler_stamina`; `features/` öneki düşer, klasörler `_` ile
birleşir, ad çakışırsa `_2`, `_3` alır).

**`import a.b` → `a/b.uw` (eski yer yedeği `features/a/b.uw`).** Noktalı yol proje kökünden `a/b.uw` dosyasını arar;
bulamazsa eski düzenin yerine `features/a/b.uw` dosyasına bakar. Klasörler arasında yalnız ada göre arama yoktur:
tek kelimelik `import kok` yalnız kökteki `kok.uw` (ya da `features/kok.uw`) dosyasını bulur. Dosya yoksa hata iki yeri
de söyler. Import edilen dosyanın son adı o dosyada ad alanıdır (`stamina.MAX`); import zinciri bir dosyanın
importladığı dosyayı da getirir:

```uw
// main.uw
import sistemler.stamina
import ozellikler.sprint

on game.start {
    display.message("hazir")
}
```

```uw
// sistemler/stamina.uw
const MAX = 100

fn deger() -> number {
    return MAX
}
```

```uw
// ozellikler/sprint.uw — kendi içinde de import yazar
import sistemler.stamina

fn kos() {
    let x = stamina.deger()
}
```

`main.uw` bir şey import ettiyse yalnız `main.uw` ve import zinciriyle ulaşılan dosyalar derlenir; ulaşılmayan
dosyalar için "not built" uyarısı çıkar (dosya silinmez, oyuna girmez; içinde `on`/`every` dinleyicisi varsa hiç
çalışmayacağı da yazılır). `main.uw` hiç import etmiyorsa bütün proje dosyaları derlenir (`lib/` altındakiler yine
yalnız import edilince girer) ve `uw fix imports` ile import satırı yazılabileceğini söyleyen bir uyarı kalır. Aynı
dosyayı iki kez import etmek zararsızdır; dosyalar birbirini import ederek döngü oluşturursa hata verir.

**`as` ile kısa ad:** bir dosyayı son adı yerine kendi seçtiğin bir adla çağırmak için `as` kullan:

```uw
// lib/uzun_hesap.uw
fn deger() -> number {
    return 42
}
```

```uw
// main.uw
import lib.uzun_hesap as hesap

on game.start {
    display.message("{hesap.deger()}")
}
```

Bağlanan ad o dosyanın ad alanıdır (`hesap.deger()`). Aynı dosyada aynı bağ adını iki kez kullanmak hatadır; hata
birine `as <başka ad>` eklemeyi önerir. `as` adı başka bir modülün adı ya da aynı dosyadaki üst düzey bir adla
çakışamaz.

**Aynı adlı iki dosya:** `a/scripts.uw` ile `b/scripts.uw` aynı projede durabilir; ikisinin de özellik adı yoldan
türetilir. Ama ikisini de aynı dosyadan import edersen ikisi de `scripts` adını ister; biri `as` almalı:

```uw
// a/scripts.uw ve b/scripts.uw — ikisinde de aynı işlev
fn selam() {
}
```

```uw
// main.uw
import a.scripts
import b.scripts as yardimci

on game.start {
    scripts.selam()
    yardimci.selam()
}
```

`as` olmadan ikinci import hata verir: `` `scripts` already names another import ... add `as <another name>` ``.
`uw fix imports --write` aynı adlı dosyalar için gereken `as` adını kendisi ekler.

**Kullanılmayan import uyarısı:** `main.uw` dışındaki bir dosyada import edilen ad hiç kullanılmazsa hata değil,
uyarı alırsın:

```uw
// lib/helpers.uw
fn f() {
}
```

```uw
// yardim.uw
import lib.helpers

fn g() {
}
```

```uw
// main.uw
import yardim

on game.start {
    yardim.g()
}
```

Bu örnekte `yardim.uw` `helpers` adını hiç kullanmıyor; `uw check` şu uyarıyı basar (hata değil):

```
warning: …\yardim.uw:1: import lib.helpers: `helpers` is never used in this file; remove the line, or keep it only if you want its listeners to run
```

Satırı silebilirsin ya da yalnız o dosyanın dinleyicileri (`on`/`every`) çalışsın diye bırakabilirsin. `main.uw` için
bu uyarı çıkmaz; çünkü `main.uw`'nun importları hangi dosyaların çalışacağını belirler.

**`uw fix imports`:** `main.uw`'nun zinciriyle ulaşılmayan dosyalar için eksik `import` satırlarını söyler:

```powershell
uw fix imports          # yalnız listeler, dosyaya dokunmaz
uw fix imports --write  # satırları main.uw'daki son import satırının hemen arkasına ekler
```

`lib/` altındaki dosyalar kütüphane sayılır, otomatik eklenmez (kullandığın yerde kendin import edersin). Aynı adlı
dosyalar için gereken `as` adını bu komut seçer.

**Dosya taşırken veya adını değiştirirken:** Derleyici her dosyaya kalıcı bir motor adı verir (`uw_<dosya>_…`) ve bunu
`slots.lock` dosyasındaki `[modules]` tablosuna yazar. Dosyayı elle taşımak bu kaydı bozar; kayıtlı oyunlardaki
değerler kaybolur. Bunun yerine komutu kullan:

```powershell
uw rename module features/x.uw lib/x.uw
```

Bu komut dosyayı taşır ve `slots.lock` kaydını yeni yola taşır; motor adları ve kayıtlı değerler korunur. Import
satırını da yeni yola göre güncellemeyi unutma (`import lib.x`). UW Studio'da Explorer'da F2 ile yeniden
adlandırmak da `slots.lock` kaydını günceller. Proje hiç derlenmediyse `slots.lock` yoktur; dosyayı doğrudan
taşıyabilirsin. `uw rename module` var olan bir dosyanın üstüne yazmaz; dosyayı elle taşıdıysan derleme hata verir
ve `uw rename module eski yeni` ile kaydı düzeltmeni söyler.

**Kilit dosyaları:** `slots.lock`, `variables.lock`, `quick_strings.lock` derleyicinin yazdığı, kayıtlı oyunları koruyan
sıra dosyalarıdır. Silme, elle düzenleme; projeyle birlikte sakla.

---

## 3. Temel Dil Yapı Taşları

### 3.1. Değişkenler, Nesne Alanları ve Aralık Sınırı (`var`, `const`, `let`)

```uw
const MAX_STAMINA = 100

// Oyun kaydında yaşayan özellik değişkeni ($uw_<feature>_sayac)
var sayac = 0

// Oyundaki her ajana yeni bir alan ekler; 0..100 dışına asla taşmaz
var agent.stamina = 100 in 0..MAX_STAMINA
```

- `let x = 10` yalnız içinde bulunduğu `{ ... }` bloğunda yaşayan geçici değişkendir.
- **Metin değişkeni:** `var baslik: text = "Notlar"` (ya da kısaca `var kayit = ""`) oyun kaydında saklanan metindir.
  `baslik = "{player.name} notları"`, `kayit += ", yeni"` (sonuna ekler), gösterirken `"{baslik}"`, boş mu diye
  `if kayit == "" { … }`. Warband iki metni birbiriyle karşılaştıramaz; yalnız `== ""` / `!= ""` yazılır.
- Ondalık sayılar (`0.5`, `2.25`), yüzdeler (`150%`), renkler (`#3FA34D`), süreler (`2 seconds`, `6 hours`, `3 days`) ve hız oranları (`15 per second`) doğrudan yazılır.
- `+`, `-`, `*`, `/` ile `+=`, `-=`, `*=`, `/=` işlemlerinde sabit nokta ölçeği (`×1000`) derleyici tarafından otomatik korunur (`2 * 3` her zaman `6`, `6 / 2` her zaman `3` verir).

### 3.1b. Kalıcı Listeler (`list[N]`)

Kalıcı listeler sabit boyutlu (`1..4096`) dizilerdir ve kayıtlı oyunda saklanır (`slots.lock` içinde kilitlenir). Elemanlar başlangıçta `0` (metin listesinde `""`) olur. Değişken dizin sınır dışına taşarsa okuma `0`/`""` döner, yazma sessizce atlanır; sabit sınır dışı dizin derleme hatasıdır.

```uw
var fiyatlar: list[4]
var kadro: list[3] of troop
var kayitlar: list[3] of text
var party.yuk: list[4]

fn toplam_fiyat(xs: list) -> number {
    let s = 0
    for x in xs {
        s += x
    }
    return s
}

fn liste_ornegi(p: party) -> number {
    fiyatlar[0] = 120
    fiyatlar[1] = 85
    kadro[0] = troop.player
    kayitlar[0] = "Tahil seferi"
    kayitlar[0] += " (Praven)"
    p.yuk[0] = 15
    let lider = kadro[0]
    display.message("{kayitlar[0]}: {lider.name}")
    return toplam_fiyat(fiyatlar) + fiyatlar.length + p.yuk[0]
}
```

- Özellik listeleri (`var fiyatlar: list[4]`) derleyicinin gizli `trp_uwstore` birliğinde tutulur; Native'in slotlarıyla çakışmaz.
- Nesne listeleri (`var party.yuk: list[4]`, `var troop.ekip: list[3] of agent`) o türdeki her nesneye kendi kalıcı listesini ekler.
- Fonksiyon parametreleri her boyuttaki özellik listesini alır: `fn f(xs: list)` veya `fn g(l: list of agent)`.
- Kayıt güvenliği: listenin slot aralığı `slots.lock`'ta kilitlenir; listenin başka bir alanın üstüne büyümesi reddedilir (daha büyük liste için yeni ad verin).

### 3.1c. Sınıflar (`class`)

`class`, kayıtlı oyunda yaşayan sabit kapasiteli (`max 1..4096`) nesne havuzu tanımlar; her alan `slots.lock`'ta kilitli bir sütun olarak tutulur. Alan türleri sayı (varsayılan değerli), oyun nesnesi veya başka sınıf, `text`, `pos` ya da sabit boyutlu `list[N]` olabilir.

```uw
class Kervan max 8 {
    sahip: troop
    cikis: party
    altin = 250
    etiket: text
    konum: pos
    stok: list[4]

    fn kar_ekle(self, miktar: number = 50) {
        self.altin += miktar
    }

    fn zengin_mi(self) -> bool {
        return self.altin >= 500
    }
}

fn kervan_yonet() -> number {
    let k = Kervan(sahip = troop.player, cikis = party.main_party, etiket = "Tuz Kervani", konum = (10, 20))
    if k != none {
        k.kar_ekle(miktar = 100)
        k.stok[0] = 12
    }
    for x in Kervan where x.zengin_mi() {
        x.free()
    }
    return count x in Kervan
}
```

- `Kervan(...)` ilk boş satırı ayırır; `max` satırın tamamı doluysa `none` (`-1`) döner. Kullanmadan önce `if k != none` ile denetleyin.
- Metotlar ilk parametre olarak `self` alır ve `k.kar_ekle(...)` biçiminde çağrılır.
- `for x in Kervan` (isteğe bağlı `where` ile) ve toplayıcılar (`count x in Kervan`, `sum x.altin for x in Kervan`) yalnız canlı satırları gezer.
- `x.free()` satırı havuza geri bırakır.
- Sınıf her yerde geçerli bir türdür: `var ana_kervan: Kervan`, `fn incele(k: Kervan)`, `var filo: list[4] of Kervan`.
- `pos` alanı `x`, `y`, `z` ve `z` ekseni dönüşünü saklar (derleyici uyarısı `W1`).

### 3.2. Zaman ve Sürekli Bloklar (`while`, `every`, `after`)

```uw
// Her kare çalışır; koşul sağlandıkça if kolu, sağlanmadığında else kolu çalışır
every frame {
    if key.held(alt) and player.agent.speed > 0.5 and player.agent.stamina > 0 {
        player.agent.speed_modifier = 150%
        player.agent.stamina -= 35 per second
    } else {
        player.agent.speed_modifier = 100%
    }
}

// Kampanya haritasında her 6 oyun saatinde bir
every 6 hours {
    troop.player.add_gold(50)
}

// Gecikmeli tek iş; tutamaçla iptal edilebilir (eski `after … as` artık hata)
var ateskes_bitisi: flow

fn ateskesi_baslat() {
    ateskes_bitisi = after 3 days {
        display.message("Ateşkes bitti")   // 3 oyun günü sonra bir kez çalışır
    }
}
```

- Bekleme süresi (cooldown) için özel bir anahtar kelime gerekmez; `mission.time` (sahne saati, saniye) veya `game.current_hours` (kampanya saati) ile normal değişken kullanılır: `player.agent.dinlenme = mission.time + 2 seconds`.

**Bekleyen fonksiyon (akış).** İçinde `wait` geçen fonksiyon modun geri kalanıyla yan yana yürür; `start` ile başlatılır.

```uw
var dalgalar: flow
var alarm = 0

fn saldiri(sayi: number) {
    for i in 0..sayi {
        if alarm == 2 {
            return                      // akış burada biter
        }
        display.message("Dalga {i + 1}")
        wait 20 seconds
    }
    wait until alarm == 0
    display.message("Her yer sakin.")
}

fn alarm_ver() {
    if not dalgalar.running {           // ikinci `start` `none` verirdi
        alarm = 1
        dalgalar = start saldiri(3)
    }
}
```

- Saniye ve dakika sahne saatiyle, saat, gün ve hafta harita saatiyle işler.
- `wait f(x)` başka bir akışı sonuna kadar yürütür, sonra devam eder; `let x = wait f()` onun cevabını alır. Yalnız akış (içinde `wait` olan fonksiyon) beklenir; ötekiler düz çağrılır.
- Tutamaç (`let h = start f()`) o tek çalışmayı gösterir: o çalışma bitince `h.running` false olur, `h.cancel()` bir şey yapmaz; `f` yeniden başlatılmış olsa bile.
- `wait`, `if`/`for`/`while` içinde de yazılır; `break`, `continue`, `return` çalışır. İçinde `wait` olan `for` motorun nesnelerinde de döner (`for a in agent`): yürüyüş bir kez sayılır ve her turda canlı yürüyüşten yeniden bağlanır — sırası gelen nesne bekleme sırasında gittiyse sonraki turlar bir kayar, küçülen ucun ötesindeki tur çalışmaz. Bekleme boyunca eski nesne tutulmaz.
- Sayı, bool ve nesne `wait`'ten sonra yaşar. Metin, konum, demet ve liste yaşamaz: `var`'da tutun ya da yeniden kurun.
- `dalgalar.cancel()` durdurur, `dalgalar.running` sürüp sürmediğini söyler.

### 3.3. Olaylar ve Fonksiyonlar (`on`, `fn`)

```uw
fn odul_ver(miktar) {
    troop.player.add_gold(miktar)
    return miktar * 2
}

on game.start {
    let toplam = odul_ver(250)
}

on menu.start_game_0.enter {
    scene.town_6_center.jump(0)
    screen.mission()
}

on key.pressed(q) {
    display.message("Q basildi")
}
```

- Başka bir özellik dosyasındaki fonksiyonu `stamina.yenile(20)` şeklinde dosya adıyla çağırabilirsiniz.
- Bir fonksiyon en çok 15 parametre alabilir (Warband sanal makinesinin 16 operand sınırı).

#### Kendi olayların (`event`, `emit`)

```uw
// features/gorevler.uw
event gorev_bitti(no: number, veren: troop)

fn bitir(no: number) {
    emit gorev_bitti(no, troop.player)
}
```

```uw
// başka herhangi bir dosya
on gorevler.gorev_bitti(no, veren) when no == 3 {
    veren.add_gold(100)
}
```

- `emit`, dinleyenlerin hepsini o anda, sonraki satırdan önce çalıştırır. Bir dinleyicideki `return` ötekileri durdurmaz; hiç dinleyen olmaması hata değildir.
- Sayı, bool, nesne, liste ve konum taşınır; metni `var`'da tutun.
- Bir olay kendi dinleyicisinden yeniden yayılamaz (derleme hatası): `after` ya da önce bekleyen bir akış kullanın.
- Dinleyiciler `main.uw`'den başlayan import sırasıyla, aynı dosyada yazıldıkları satır sırasıyla çalışır.

### 3.3b. Olaylar ve akışlar

Kısa özet: **olay** bir şeyin olduğunu duyurur (`event`/`emit`/`on`); içinde `wait` geçen fonksiyon **akış** olur ve
`start` ile başlar; `after` tek seferlik gecikmedir. Aşağıdaki dört örnek de olduğu gibi derlenir.

#### `on` ve `max N` — dinleyici kaç kopya koşabilir?

`on` bir olaya dinleyici bağlar. Dinleyicinin gövdesinde `wait` varsa her gelen olay adsız bir akış başlatır; `max N`
(N: 1..255, varsayılan 1) aynı anda en çok kaç kopya koşacağını söyler. `max`, `when`'den önce ya da sonra yazılabilir
(ikisi birden hata). `when` önce sınanır: koşulu tutmayan olay kopya yerini yakmaz. Bütün kopyalar meşgulken gelen olay
bu dinleyici için düşer. `wait` içermeyen dinleyicide `max` hata; motor olaylarının (`on mission.*`, `on game.*`, ...)
dinleyicisi `wait`/`max` almaz.

```uw
var haber = 0

event dalga_bitti(no: number)

// Bu dinleyici bir `wait` içerdiği için adsız bir akıştır: en çok 2 kopya koşar.
on dalga_bitti(no) max 2 when no > 0 {
    haber = haber * 10 + no
    wait 1 second
    display.message("Dalga {no} bitti")
}

on mission.after_mission_start {
    emit dalga_bitti(1)
    emit dalga_bitti(2)
    emit dalga_bitti(3)   // iki kopya meşgul: bu emit bu dinleyici için düşer
}
```

#### `wait`, `start` ve `cancel` — akışı başlat, bekle, durdur

- Saniye ve dakika sahne (görev) saatiyle, saat, gün ve hafta harita (oyun) saatiyle işler.
- `fn` içinde `wait` varsa o fonksiyon akıştır. `start f(..)` onu başlatır ve bir `flow` tutamacı döner; `h.running`
  koşup koşmadığını, `h.cancel()` o koşuyu durdurmayı söyler. `f.cancel_all()` bütün kopyaları durdurur, `f.count`
  koşan kopya sayısını verir.
- `wait 2 seconds` süre bekler; `wait until koşul` koşul sağlanana kadar her adımda yeniden bakar.
- Akış içinde `wait f(..)` başka bir akışın bitmesini bekler; `let x = wait f()` onun cevabını alır.
- Metin ve konum `wait`'i geçemez: onları `var`da tutun ya da beklemeden sonra yeniden kurun.

```uw
var dalga: flow
var sayac = 0

fn saldiri() {
    sayac += 1
    display.message("Dalga {sayac} basladi")
    wait 2 seconds                 // görev (sahne) saati
    wait until sayac >= 3          // koşul her adımda okunur
    display.message("Her dalga bitti")
}

on mission.after_mission_start {
    dalga = start saldiri()        // akışı başlat, tutamacı sakla
}

on key.pressed(q) {
    if dalga.running {
        display.message("hala suruyor")
    }
    dalga.cancel()                 // süren koşuyu durdur (bitmişse zararsız)
}
```

#### `wait olay(..) when` — belirli bir olayı koşulla bekle

`wait gorev_bitti(no) when no == 3` akışı, `gorev_bitti` olayı gelip koşul tutana kadar bekletir. `when` olay geldiği anda
olayın değerleriyle sınanır; koşulu tutan olayın değerleri saklanır ve akış sonraki adımda `no` ile devam eder. `when`
yazılmazsa her gelen olay kabul edilir. Olay değer döndürmez: `let x = wait gorev_bitti(no)` hata, değerleri parantezdeki
adlarla okuyun. Akış o `wait`te değilken ya da zaten bir olay bekliyorken gelen ikinci olay düşer. `wait` öncesindeki bir
`let` `when` içinde görünmez (hata); kalıcı değeri `var`da tutun. Aynı yazım kullanıcı olayları için olduğu gibi motor
olayları (`mission.<tetik>`, `game.<kanca>`, `scene_prop.<prop>.<tetik>`, `key.pressed`/`key.released`) için de geçerlidir.

```uw
var odul = 0

event gorev_bitti(no: number)

fn odul_bekle() {
    // Olay ancak bu akış bu `wait`teyken ve koşul sağlanınca saklanır.
    wait gorev_bitti(no) when no == 3
    odul = 100
    display.message("3. gorev tamam, odul: {odul}")
}

on mission.after_mission_start {
    start odul_bekle()
}

on key.pressed(q) {
    emit gorev_bitti(2)   // koşul tutmaz: akış beklemede kalır
    emit gorev_bitti(3)   // koşul tutar: akış sonraki adımda uyanır
}
```

#### `after` — tek seferlik gecikme

`after 3 days { … }` blok bir kez, 3 oyun günü sonra çalışır. Deyim olarak yazılabilir ya da değeri bir `flow`
tutamacına verilir: `h = after 3 days { … }`. Ardından `h.cancel()` bekleyen gecikmeyi iptal eder. Eski `after … as ad`
ve `cancel ad` yazımları artık hata verir; tutamaç biçimini kullanın.

```uw
var baris = 0
var baris_sonu: flow

on game.start {
    baris = 1
    // `after` bir akış değeri verir; tutamaçla iptal edilebilir.
    baris_sonu = after 3 days {
        baris = 0
        display.message("Baris sona erdi")
    }
}

fn barisi_bitir() {
    baris_sonu.cancel()
    baris = 0
}
```

### 3.4. Ekran Göstergeleri (`ui.bar`, `ui.text`)

```uw
ui.bar stamina_bar {
    value    = player.agent.stamina
    max      = 100
    position = bottom_left
    size     = (220, 14)
    color    = #3FA34D
    label    = "Stamina: {player.agent.stamina}"
}
```

Metnin içine `{…}` ile değer yazılır: `"Altın: {gold}"`. Sayılar tam birim gösterilir (`75.6` → `75`), metin sabitleri olduğu gibi girer; bir metinde en çok 8 sayı olur. Oyunun metinleri de girer: `"{troop.player.name} şehre girdi"`, `"{text.store_date(0)}"` (kitin `str_store_*` işlemleri, kitin adlarıyla). Metin sayı değildir: gösterilir, değişkene konmaz ya da toplanmaz. Değerli bir etiket HUD açılırken dolu gelir ve her karede yeniden yazılır, yani değeri izler. Arkadaki yazmaçlar (`reg52..reg59`, `s60..s67`) derleyicinindir, UW kodunda görünmez.

Bütün `ui.*` bileşenleri tek bir paylaşımlı HUD sunumunda (`prsnt_uw_hud`) toplanır; envanter veya konuşma ekranı HUD'u kapattığında derleyicinin kare dağıtıcısı onu kendiliğinden geri açar.

### 3.4b. Menüler (`menu`, `extend menu.<ad>`)

```uw
var geceler = 0

menu kamp_yeri {
    text = "Yol kenarına çadır kurdun. Kampta geçen gece: {geceler}."
    on enter { }                                   // menü her açıldığında (isteğe bağlı)
    option dinlen "Sabaha kadar dinlen (8 saat)" when geceler < 100 {
        geceler += 1
        game.rest_interactive(8, 5, 1)             // kitin rest_for_hours_interactive'i: 8 saat, 5x hız
        screen.return()
    }
    option ayril "Kampı topla" { screen.return() }
}

extend menu.camp {                                 // Native'in "Camp" menüsüne seçenek ekler
    option kamp_kur "Burada kamp kur" { kamp_yeri.jump() }
}
```

- Menü metni ve seçenek metni `{…}` ile değer gösterir; değer menü açılırken (seçenekte: listelenirken) doldurulur.
- `when` tutmadığı sürece seçenek listede görünmez.
- Kitin isteğe bağlı parametreleri yazılabilir de, atlanabilir de: `game.rest(8)` ya da `game.rest(8, 5, 1)`.

### 3.4c. Kitin genel değişkenleri (`global.<ad>`)

Native'in kendi genel değişkenleri `global.` ile okunur ve yazılır: `global.current_town` içinde bulunduğun şehir ya da
köydür (`$current_town`). Değer motordaki gibidir: bir nesnenin kimliği ya da tam sayı (`global.g_cheat_mode == 1`).
Adlar kitin `variables.txt` listesinden gelir; listede olmayan ad hata verir.

```uw
var party.mill              // her köyde bir alan, kayıtla saklanır
fn has_mill(v: party) { return v.mill }
extend menu.village {
    option build "Build a mill (500 denars)" when player.gold >= 500 and has_mill(global.current_town) == 0 { … }
}
```

### 3.4d. Konumlar (`let p = …position`)

`let p = player.agent.position` konumu bir ada bağlar; kitin konum kelimeleri onu alır: `pos.move_y(p, -800)` (8 m geri,
kit santimetre sayar), `pos.move_z(p, 400)`, `mission.cam_set_position(p)`, `mission.cam_animate_to_position(p, 6000, 0)`.
`(x, y)` ya da `(x, y, z)` de bir konumdur. Not: derleyicinin konum yazmaçları sekiz tanedir ve sırayla kullanılır; bir
bloğun içinde aynı anda sekizden çok konum tutma.

### 3.4e. Diyalog satırları (`talk`, `reply`) ve kitin slotları

```uw
fn is_lord(t: troop) { return t.occupation == slto.kingdom_hero }   // kitin slot_troop_occupation'ı
fn relation(t: troop) { return t.player_relation }

talk start -> lord_start "Ah, {player.name}, my friend!" when is_lord(global.g_talk_troop) == 1 and relation(global.g_talk_troop) > 10
reply lord_start -> close_window "I must go." { display.message("Bye") }
```

- `talk <durum> -> <durum> "Metin"` karşı tarafın, `reply …` oyuncunun satırıdır. Satır, kitin aynı durumdaki satırlarının
  önüne girer: koşulu tutarsa Native'in satırı yerine o görünür. `close_window` konuşmayı bitirir.
- Kitin nesne slotları kolay adlarıyla okunur ve yazılır (`t.occupation`, `t.player_relation`; liste
  `kit-meta/easy/slots.json`); değer motordaki gibidir.

### 3.4f. Yeni kayıt (`new <tür> <ad> like <kitin kaydı>`)

```uw
new troop river_guard like swadian_recruit {
  name "River Guard"
  plural_name "River Guards"
}

on game.start {
    party.main_party.add_members(troop.river_guard, 5)
}
```

- Kitin bir kaydı kopyalanır, yazılan alanlar değişir. Süslü parantezin içi kitin kayıt düzenidir (`alan değer`, her satıra
  bir alan; alan adları `kit-meta/records/<tablo>.toml`'da, `uw new --from native` aynı düzeni yazar). Yanlış alan adı hata verir.
- Yeni kayıt kodda kitin kaydı gibi anılır: `troop.river_guard`.
- Eklenen her kaydın yeri `slots.lock`'ta (`[new_troops]` …) tutulur; silinen bir birlik görünmez bir yer tutucu olarak kalır.

### 3.4g. Sahne nesnesi olayları (`on scene_prop.<ad>.<olay>`)

```uw
new scene_prop cuttable_tree like destroy_tree_a {
  scene_prop_flags [sokf_destructible, sokf_show_hit_point_bar]
}
on scene_prop.cuttable_tree.init(p: prop) { p.hit_points = 300 }
on scene_prop.cuttable_tree.destroy(p: prop) { … }
```

Kit bu olayları (`ti_on_scene_prop_*`) yalnız sahne nesnesinin kendi kaydında çalıştırır; UW de onları oraya koyar. İlk değer
olayın ilk değeridir (`hit`, `init`, `destroy`: nesnenin örneği; `use`: kullanan karakter).

### 3.4h. Kitin betikleri (`script.<ad>(…)`)

Native'in kendi betikleri adıyla çağrılır: `script.give_center_to_faction(party.town_6, faction.kingdom_2)`. Argümanlar
motordaki gibi gider (nesne kimliği, tam sayı); değer olarak kullanılırsa betiğin cevabı (`reg0`) gelir.

### 3.4i. Motor kancaları (`on game.<ad>`) ve Native'i adıyla değiştirmek (`override`)

**Kancayı dinlemek.** Motorun çağırdığı her `game_*` betiği `on game.<ad>` ile dinlenir: kitin 49 kancası
(`kit-meta/hooks.toml`) ve kitte olmayan ama 1.174 motorunun adıyla aradığı 6 kanca (`kit-meta/engine_hooks.toml`;
adlar oyunun `rgl_log.txt` günlüğünden, ör. `game.character_screen_requested` = haritada C). Kitin kancasında blok
Native'in kendi kodundan **sonra** eklenir; motorun ek kancasında o adla yeni betik yazılır. Her dinleyici kendi
`try` bloğundadır: tutmayan bir `when` Native'i ya da başka dinleyiciyi atlatmaz. Parantezdeki ad kancanın ilk
parametresini alır. Kancaya cevap: `game.trigger_result = …`.

```uw
// Karakter ekranını engelle, yerine kendi ekranını aç (oyunda denendi, examples/probes/start_probe)
on game.character_screen_requested {
    game.trigger_result = 1
    sheet.start()
}
```

**Native betiğini adıyla değiştirmek** (`override script.<ad>`; parametreler parantezde, türü yazılmazsa kitin
yorumundan ya da adından gelir: `(troop, party)`):

- `override script.x(a, b) { … }` → Native'in gövdesi tamamen bunun olur. Bir betiğin tek sahibi olur; ikinci tam
  değiştirme derleme hatasıdır.
- `override script.x when false` → betiğin gövdesi boşaltılır (Native o işi hiç yapmaz).
- `override script.x(a) { önce; native(); sonra }` → Native'in kendi kodu yerinde çalışır, öncesine ve sonrasına
  eklenir. `native()` bir kez yazılır; birden çok sarma `import` sırasıyla iç içe geçer.
- `override script.game_<kanca>(a, b) -> number { … return v }` → kancanın cevabını sen verirsin
  (`set_trigger_result`; Native'in kendi betikleri cevabı `reg0`'dan okuduğu için oraya da yazılır). Yazı cevaplı
  kancada `-> text` (kanal `s0` ya da `result_string`, kitin yorumundan); yanlış tür hatası hangisini yazacağını söyler.
  Türsüz sayı parametresi ×1000 ölçekte okunur (UW sayıları gibi).
- `override script.x(a) when k { … }` → koşul tutarsa senin gövden, tutmazsa Native'inki (`-> T` ile de olur;
  `native()` ile birlikte yazılamaz).

Menü, seçenek, diyalog satırı ve kayıt için de aynı kelime (adlar atlastan doğrulanır):
- `override menu.<ad> ("yeni metin")? { … }` → Native menüsü açıldıktan sonra senin kodun çalışır, başlık değişebilir.
- `override menu.<ad>.<seçenek> ("yeni metin")? (when k)? { … }` → tek seçeneği değiştirir; `when false` gizler.
- `override dialog.<durum>[n] …` → durumun n. satırı (Native satırları 0'dan sayılır).
- `override <tür>.<ad> { alan = değer }` → tek kaydın alanlarını değiştirir.
- `override menu.<ad> when k {…}` de koşullu. Henüz yok: seçenek/diyalogda koşula göre "Native ya da yeni", `ad#n`, tetik ezme (ROADMAP E11k). Deneme modu: `examples/probes/override_menu_probe`.

`native.lock` (`slots.lock`'un yanında; commit'le): ezdiğin/sardığın Native betiklerinin parmak izini tutar. Kit
değişirse `uw build` hiçbir şey kurmadan durur; değişikliğe baktıktan sonra `uw build --relock <tablo>.<id>` (ya da
`--relock all`). Ezilen betikler, bütün-kayıt ezmeleri ve açılış bloğunu değiştirdiğin menüler kilitlenir; menü metni, seçenek düzenlemesi, `native()` sarması ve diyalog satırları kilitlenmez.

```uw
// Her asker haftada 1 dinar, kahramanlar 0 (oyunda denendi, examples/probes/override_probe)
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}
```

### 3.5. Oyunun Kendi Kelimeleri (Kit Varlıkları ve İşlemleri)

UW'de motor kelimeleri uydurulmaz; Module System kitindeki tüm kayıtlar ve işlemler noktalı adlarla kullanılır:
- **Varlıklar:** `troop.player`, `troop.king_harlaus`, `party.main_party`, `party.town_6` (Praven), `scene.town_6_center`, `faction.kingdom_1`, `item.practice_sword`, `menu.town`...
- **Sabitler:** `ca.strength`, `skl.ironflesh`, ` wpt.one_handed_weapon`...
- **Özellikler, sorgular ve eylemler:**
  - Okuma/yazma: `player.agent.hit_points`, `player.agent.speed_modifier = 120%`, `player.agent.speed.y`
  - Parametreli okuma ve koşullar: `let para = troop.player.gold`, `let esya = player.agent.wielded_item(0)`, `if troop.player.has_item_equipped(item.practice_sword) { ... }`
  - Eylemler: `troop.player.add_item(item.practice_sword, 0)`, `party.main_party.relocate_near_party(party.town_6, 1)`

### 3.6. Native'i oku (`uw view`)

Kitin ne yaptığını Module System'e bakmadan okumak için `uw view` vardır.
Bu komut hiçbir şey yazmaz; Native'i çekirdek dilde, satır satır gösterir.
Yazamadığı işlemler kitin kendi biçiminde kalır — hiçbir satır gizlenmez,
atılmaz; o liste dilin "henüz söyleyemedikleri" listesidir.

- `uw view` — ölçü: hangi tabloda işlemlerin yüzde kaçı tek satır yazılabiliyor,
  en sık kit biçiminde kalan işlemler hangileri (`--top N` sayıyı değiştirir,
  `--atlas <dosya>` atlası değiştirir). Ölçü satır satır sayar: `try_begin` ya da
  `eq` gibi işlemler blok görünümünde `if` olarak yazılsa bile ölçüle "kaldı" sayılır.
- `uw view menu.<ad>` — bir menünün tamamı: bayrakları, metni, resmi, giriş bloğu
  ve menü geçişleri, her seçeneği (`menu.<ad>.<seçenek>`) kendi `when:` (koşul) ve
  `body:` (sonuç) bloklarıyla; okunamayan seçenek de olduğu gibi gösterilir.
- `uw view dialog.<durum>` — bir diyalog durumunun bütün satırları; her satırın
  yanında anahtarı vardır: `dialog.<durum>[<sıra>]` (0'dan başlar, hazırlık
  satırları da sayılır). `uw view dialogs` durumları ve satır sayılarını listeler;
  `uw view dialog.<durum>[<sıra>]` tek satırı gösterir.
- `uw view script.<ad>` — bir betiğin bloğu.
- `uw view --verify` — bütün yazılan satırları geri derleyip aynı işleme döndü mü
  diye denetler; uyuşmazlık varsa raporlar ve hata koduyla çıkar (`--limit N` bloğu
  sınırlar, `--txt <klasör>` derlenmiş bir mod klasörünü denetler). Bugün uyuşmazlıklar
  vardır (slot yazımları baskın) — temiz corpus iddia edilmez.

Örnekler (her biri aynı işleme geri derlenebilir):

- `jump_to_scene` → `scene.town_6_center.jump(0)`
- `troop_raise_attribute` → `troop.player.raise_attribute(ca.strength, 3)`
- `(assign, $g_x, 1)` → `global.g_x = 1`; `(val_add, :x, 5)` → `x += 5`
- betik çağrısı → `script.change_troop_renown(troop.player, 5)`, slot →
  `troop.player.renown = 500`, metin işi → `text.store_string(s10, "…")`

Koşullar ve döngüler de okunur olur: `try_begin … else_try … try_end` →
`if … { … } else if … { … } else { … }`; `eq/neq/lt/le/gt/ge` → `==/!=/</<=/>/>=`
(`neg` işaret çevirir), `is_between` aralığa, `this_or_next` → `or`; `try_for_*` →
`for a in agent where … { … }`, aralık → `for i in 0..10 { … }`. Yazılamayan koşul,
satırın üstünde `(kit conditions)` olarak kalır ve ham hâli yorumda gösterilir.

Üç uyarı: (1) Sayılar motorun ham birimleriyle yazılır (ölçek çevrimi görünümde
yapılmaz; çıplak sayıların geri derlemesi bu yüzden her zaman aynı işlem olmayabilir —
`--verify` bunu sayar). (2) `$g_…` globali ve yazmaçlar artık yazılır (`global.g_x`,
`reg3`, `s5`), ama nesne yerindeyken (`jump_to_menu $g_x`) satır kit biçiminde kalır;
motorun `{…}` delikli metinleri de kit biçiminde kalır. (3) `uw view` çıktısı bir proje
dosyası değildir, okuma yardımcısıdır. Kırık hedef (olmayan durum/menü, aralık dışı
satır) hata verir ve geçerli aralığı söyler.

---

## 4. Komut Satırı Araçları (`uw`)

| Komut | Ne İşe Yarar? |
|---|---|
| `uw create <mod_adı>` | Yeni bir çekirdek UW modu başlatır (`<mod_adı>/main.uw` + `features/`). |
| `uw build [klasör]` | Projeyi denetler, yalıtılmış staging kopyasında kitle derler, maliyet raporunu basar ve Warband `Modules/` altına kurar (`--no-install` kurulumu atlar). |
| `uw check [klasör]` | Derlemeden hızlı hata kontrolü yapar (`--json` editör eklentisi içindir). |
| `uw fix imports [klasör] [--write]` | `main.uw`'nun import zinciriyle ulaşılmayan dosyalar için eksik `import` satırlarını listeler; `--write` bunları `main.uw`'ya ekler. |
| `uw rename module <eski.uw> <yeni.uw> [klasör]` | Bir proje dosyasını taşır/adını değiştirir ve `slots.lock` kaydını günceller; motor adları ve kayıtlı değerler korunur. |
| `uw view` | Native'i çekirdek dilde okur: ölçü (tablo başına), `menu.<ad>`, `dialog.<durum>[<n>]`, `script.<ad>` tek görünümü; yazılamayan satır kit biçiminde kalır (§3.6). `uw view --verify` yazılan satırların geri derlemesini denetler. |
| `uw coverage` | Tablo/kanca/işlem altın test kapsamasını ve çekirdek dilin kitten kaç işleme ulaşabildiğini gösterir (`--all` ayrıntı verir). |
| `uw explain <ad>` | Herhangi bir Native kaydını (ör. `praven`, `king_harlaus`, `trp_player`), kimlerin ona bağlandığını ve çevirilerini açıklar (`--tr` Türkçe metinleri ekler). |
| `uw browse [arama]` | Terminal içinde etkileşimli Native atlas gezgini açar. |
| `uw find "<metin>"` | Bir adın veya cümlenin geçtiği bütün kayıtları ve dil çevirilerini bulur. |
| `uw words` | Kolay söz dağarcığındaki (`kit-meta/easy/ops.json`) kelimeleri listeler ve arar. |
| `uw corpus <klasör>` | Açık kaynak mod klasörünü tarayıp gerçek işlem/tetik kullanım istatistiklerini `kit-meta/corpus/` altına çıkarır. |
