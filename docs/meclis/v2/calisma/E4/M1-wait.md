# M1 — `wait` / zamanda akan kod (akış) — uzlaşma masası kararı

> Taraflar: 1 (dil), 2 (derleyici), 3 (motor G2/G5), 6 (risk), 7 (kırmızı), 8 (sınav D-1 §4.5). Bağlayıcı zemin: CATISMA §1
> (U1 `when`, U9 bellek: `wait` çerçevesi `uwstore` **sütunlarında**, satır şeridi yok; U12 kapalı kelime listesi; U13 kilit
> yalnız büyür; U15 sessizlik yasağı). Bugünkü kod: `lower/time.rs` (iki dağıtıcı; `$uw_clock_ms` kayıtlı, yalnız görevde
> akar, hiç sıfırlanmaz; `after` = tek "vade" globali), `lower/mod.rs:2142` `detached_block` (dış `let` görmez),
> `cancel NAME` (`parse.rs:707`). Kitte tek oyunculu "görev bitti" tetiği yok (`header_triggers.py`: yalnız
> `ti_before/after_mission_start`, `ti_on_leave_area`; `ti_on_multiplayer_mission_end` çok oyunculu).

## 1. Karar

| # | Soru | Karar |
|---|---|---|
| 1 | Bildirim | **Çıkarım.** Gövdesinde (doğrudan ya da `wait f()` ile) `wait` geçen `fn` bir **akıştır**; imzada kelime yok (`flow fn`, `-> task` yok). Hover/rapor "flow" der. |
| 2 | Çağrı | **Açık zorunlu:** `start f(..)` (yanında koşar, tutamaç döner) ya da akış içinde `wait f(..)` (sonuna dek bekler, dönüş değeri alınır). Düz `f()` = hata E-M1-01. |
| 3 | İkinci başlatma | Yer doluysa `start` **hiçbir şeyi bozmaz, `none` döner**; `--debug` derlemede `uw log`'a "start ignored" satırı. Yeniden başlatma = genel parçalar: `f.cancel_all(); start f(..)`. Ayrı `restart/ignore` kelimesi yok. |
| 4 | Çok örnek | Tek sınır kelimesi **`max N`** (1..255), imzada: `fn patrol(a: agent) max 16 { }`. Yazılmazsa `max 1`. |
| 5 | İptal | **Yöntem:** `h.cancel()`, `f.cancel_all()`; okuma: `h.running`, `f.count`. `stop` yok; bugünkü `cancel NAME` deyimi kalkar (E-M1-07). |
| 6 | Yereller | `wait`'i geçen (canlılık analizi) yereller + durum + vade + kuşak → **örnek çerçevesi**, `uwstore` sütunu başına bir alan, satır = örnek `k` (U9). Geçmeyen yerel yazmaçta kalır. |
| 7 | Metin/konum `wait`'i geçer mi | **Geçmez** (v1 dürüst sınırı) → E-M1-03 "kalıcı `var` kullan". Nesne kimliği (agent, troop, party…) sayıdır, geçer. |
| 8 | Kayıt | Tek dosya **`flows.lock`**. Görevde başlayan örnek görev biterse "baştan oynar" (VISION:42); haritadaki örnek kayda girer; kuşak değişirse yüklemede iptal + günlük (§4). |
| 9 | `every`/`after` | `after D { B }` = **akış şekeri**: `{ anon.cancel_all(); start anon() }`, `anon` = `{ wait D; B }` (bugünkü "yeniden kur" davranışı birebir; artık dış `let` görür). `every` **ayrı yapı kalır** (kimse başlatmıyor; faz yayma bugünkü gibi); anlamı belgede `loop { wait D; B }` diye yazılır. |
| 10 | `wait <olay>` | **Var:** `wait <olay>(<ad>..) [when <ifade>]`; `on` ile dinlenebilen her olay (kit olayı ya da kullanıcı `event`'i) beklenebilir. |
| 11 | Kullanıcı olayı | `event quest_done(q: number)` · `emit quest_done(3)` · `on quest_done(q) { }`. Dinleyiciler eşzamanlı, import sırasıyla; dönüş değeri yok. |
| 12 | Tutamaç türü | **`flow`** (tür adı, anahtar kelime değil; `number`, `agent` gibi), varsayılan `none`. Dinleyiciden dinleyiciye yalnız `var` ya da nesne alanıyla geçer: `var guard: flow`, `var agent.farewell: flow`. |
| 13 | Dinleyicide `wait` | `on …`/`every …` gövdesinde `wait` varsa gövde **adsız akıştır** (`max 1`, imzada `max N` yazılabilir: `on x(a) max 8 {}`); meşgulken gelen olay kuralı 3 ile `none`. Motora değer döndüren kancada yasak (E-M1-02). |
| 14 | Saat | Birimden: `frame`, `seconds`, `minutes` = görev saati (`$uw_clock_ms`); `hours`, `days`, `weeks` = oyun saati. Süre bir ifade olabilir: `wait d seconds`. Karışık zincir serbest; `uw build` her `wait`'in saatini basar. |
| 15 | Harita bağlamında `wait N seconds` | Akışın bütün başlatma yerleri statik olarak harita ise **hata** E-M1-04. Karışık/bilinmiyorsa izinli; örnek haritadayken görev-saatli duruma girerse iptal + günlük. |

**Anlam (derleyicinin ürettiği).** `start f(a)` ilk `wait`'e kadar **hemen, çağıranın içinde** koşar (JS `async` gibi; motor
sırasına bağlı işler kaymaz), sonra boş satır `k`'ye çerçeve yazar ve tutamaç döner. Tutamaç tek sayı:
`h = ((kuşak·256) + k)·256 + fid` (`fid` `flows.lock`'tan, 0 = `none`); satır yeniden kullanılınca satır kuşağı artar, bayat
tutamaçla `cancel` hiçbir şey yapmaz. Her durum statik bir **"görev-bağlı"** bayrağı taşır: o durumda görev türünden
(agent, sahne nesnesi örneği) yerel taşınıyor ya da görev saati bekleniyorsa. Görev-bağlı durumları yalnız görev dağıtıcısı
(`script_uw_mission_frame`) adımlar; ötekileri hem görev dağıtıcısı hem yeni harita adımlayıcısı (`script_uw_flow_map`,
aralık 0 basit tetik, G4) adımlar. Görev bitişi: kitte tetik yok → görev dağıtıcısı her karede `$uw_in_mission = 1` yazar;
harita adımlayıcısı onu 1 görürse görev-bağlı bütün örnekleri iptal eder (günlük) ve 0 yazar. `wait until c`: `c` yan etkisiz
(U1 denetimi), bağlamının her adımında okunur. `wait olay(x) when c`: derleyici o olaya gizli dinleyici ekler; dinleyici
bekleyen örneklerin çerçevesine `x`'i yazar, `c`'yi sınar, durumu "hazır" yapar; devam bir sonraki adımda (iç içe yeniden
giriş yok). `wait f()` = `f`'nin durum makinesi çağıranın içine açılır (inline; alanları çağıranın çerçevesine), akış çağrı
grafiği döngüsüzdür (E-M1-05). `emit` = dinleyici betiklerine sıralı `call_script`; olay kendi dinleyicisinden statik olarak
yeniden yayılırsa E-M1-08. G2 (tetik `delay`) kullanılmaz: yerel taşımaz, tetik başına tek (koltuk 3 kanıtı).

```uw
// farewell.uw — D-1 (§4.5) yeni biçimde: `flow fn` yok, `start` var
import lib.vn
fn farewell(father: agent) {                    // içinde wait var → akış (max 1)
    let p = father.position                     // konum: wait'i geçmiyor → yazmaçta kalır
    pos.move_y(p, -600) ; pos.move_z(p, 250) ; mission.cam_set_mode(1, 0, 0)
    mission.cam_animate_to_position(p, 3000, 0)
    wait 3 seconds
    vn.say(troop.alex_father, "So the King's men want you. Take my bow.", "I'll come back.", "Come with me.")
    wait until vn.open == 0
    if vn.answer == 2 { vn.say(troop.alex_father, "My place is here, son.", "Goodbye.", "") ; wait until vn.open == 0 }
    player.add_item(item.hunting_bow)
    wait 2 seconds
    mission.cam_set_mode(0, 1500, 0)
}
var said_goodbye = 0
var scene_flow: flow                            // tutamaç öteki dinleyiciye var ile geçer
on mission.start when said_goodbye == 0 and mission.scene == scene.village_1 {
    said_goodbye = 1 ; scene_flow = start farewell(troop.alex_father.agent)
}
on mission.agent_killed(a: agent) when a == troop.alex_father.agent { scene_flow.cancel() }
// D-3: olay + gün bekleme (görevde başlar, haritada sürer: görev-bağlı değil)
event quest_done(q: number)
fn chain() { wait quest_done(q) when q == 3 ; wait 2 days ; emit quest_done(4) }
```
P0: sinematik (D-1/D-2), görev zinciri (D-3), devriye/dalga (`max N`, H-1), elle "faz globali + zaman damgası" deyiminin
(E1-03) tamamı — iki kelime (`wait`, `start`) + iki (`event`, `emit`) + bir tür (`flow`) ile. **Turnusol:** evet — Python
`await`/asyncio `Task.cancel()`, JS `async`, Lua eşyordamı, C# `event`; hiçbiri sinematik/devriye bilmez.

## 2. EBNF parçası (DIL_V1'e)
```ebnf
fn_decl      = "fn" ident "(" [ params ] ")" [ "->" type ] [ "max" int_lit ] block ;
listener     = "on" event_path [ "(" params ")" ] [ "max" int_lit ] [ "when" expr ] block ;
event_decl   = "event" ident "(" [ params ] ")" ;
emit_stmt    = "emit" ident "(" [ args ] ")" ;
wait_stmt    = "wait" wait_target ;                      (* yalnız akış gövdesinde *)
wait_target  = duration
             | "until" expr
             | event_path [ "(" ident { "," ident } ")" ] [ "when" expr ]   (* ad olay ise *)
             | call ;                                    (* ad akış fn ise; değer: let x = wait f(..) *)
duration     = expr time_unit ;
time_unit    = "frame" | "frames" | "second" | "seconds" | "minute" | "minutes"
             | "hour" | "hours" | "day" | "days" | "week" | "weeks" ;
start_expr   = "start" call ;                            (* tür: flow *)
after_stmt   = "after" duration block ;                  (* şeker; değer: flow *)
every_item   = "every" duration block ;
type         = … | "flow" ;
(* yöntemler (yeni sözdizimi değil, tür üyesi): h.cancel(), h.running, f.cancel_all(), f.count *)
```
`wait f()` ile `wait olay()` ayrımı ad çözmede (ad alanı tek; olay ve fn aynı adı alamaz). Kapalı kelime listesine (U12)
giren: `wait`, `until`, `start`, `event`, `emit`, `max`, `after`, `every`; çıkan: `cancel`, `as` (after'daki).

## 3. Hata ve uyarı metinleri
```
E-M1-01 farewell.uw:21:39: error: `farewell` waits (line 6), so it cannot be called like a normal function.
        help: `start farewell(..)` runs it alongside and returns a `flow`; inside another flow, `wait farewell(..)` runs it to the end.
E-M1-02 hooks.uw:4:5: error: `wait` is not possible here: this listener returns a value to the engine (`game.get_troop_wage`).
        help: `start` a flow from the listener and return the value at once.
E-M1-03 farewell.uw:9:9: error: `line` is text and lives past `wait 3 seconds` (line 10); text and positions cannot cross a `wait` in v1.
        help: keep it in a `var` (saved) or build the text again after the wait.
E-M1-04 caravan.uw:7:5: error: `wait 30 seconds` uses mission time, but `escort` is only started on the map (menu.town, line 40), where mission time does not move.
        help: use `hours`/`days`, or start it from a mission listener.
E-M1-05 story.uw:12:5: error: `wait intro()` makes a loop of flows: intro -> outro -> intro.
        help: flows that wait for each other cannot be recursive; use `start` and a `var` to hand over.
E-M1-06 patrol.uw:1:27: error: `max 300`: a flow keeps at most 255 copies at once.
E-M1-07 truce.uw:9:5: error: `cancel truce_end` is the old form.
        help: `var truce_end: flow` … `truce_end = after 3 days { … }` … `truce_end.cancel()`.
E-M1-08 events.uw:5:5: error: `emit quest_done` inside a listener of `quest_done` would call itself forever.
W-M1-01 village.uw:20:5: warning: `wait 2 hours` in a mission-bound step (it holds agent `father`): game time may not move in missions; the flow is cancelled when the mission ends.
log     [uw] farewell: already running (max 1), start ignored  (village.uw:21)      — yalnız --debug
log     [uw] escort: saved copy is from an older version (flows.lock gen 3 -> 4), cancelled
```

## 4. Kayıt (save) etkisi
- **`flows.lock`** (slots.lock yanında, yalnız büyür): `[flow.<feature>.<fn>] fid = 7, gen = 3, store = "uwstore_4",
  columns = ["state","due","rowgen","mission","father"], states = "<parmak izi>"`. `fid` asla yeniden verilmez; silinen akışın
  satırı `retired = true` kalır (bayat tutamaç = no-op). Sütun ekleme serbest (eski kayıtta 0 okunur).
- **Kuşak:** parmak izi = durum sayısı + her durumun bekleme türü + taşınan yerellerin ad/tür listesi. Değişirse `gen+1`;
  çerçevedeki `gen` derlenen sabitten farklıysa dağıtıcı örneği iptal eder + günlük (yanlış adımdan devam asla). Bir
  durumun yalnız gövde kodu değişirse kuşak artmaz (düzeltme bekleyen örneğe uygulanır) — rapor "N akış yeni koduyla sürer"
  der. Her derlemenin kayıt etkisi raporu (U13): "escort: states changed → saved copies will be cancelled on load".
- **Görev:** görevde kayıt yok; görev-bağlı örnekler görev bitince iptal (VISION:42 "baştan oynar"). Görevde başlayıp
  görev-bağlı olmayan duruma geçen örnek (D-3) haritada sürer ve kayda girer.
- **`after` uyumu:** taşınan yereli olmayan `after` bugünkü tek vade globalini (`$uw_<f>_after<k>`, `variables.lock`) aynen
  kullanır; eski kayıttaki bekleyen `after` kaybolmaz. `as NAME` biçiminden göçte `var NAME: flow`'a atanan `after`
  eski `$uw_<f>_after_NAME` globalini devralır.
- **Kıran değişiklikler:** akışa `wait` eklemek/çıkarmak, taşınan yereli yeniden adlandırmak (kuşak artar → bekleyenler
  iptal); `max`'ı düşürmek (fazla satırlar iptal, rapor uyarır); akışı silmek (`retired`).

## 5. Muhalefet şerhi
- **Koltuk 7 (düz çağrı başlatır, Lua gibi):** "En az yazım." Ret: düz çağrının sessizce eşyordam açması ikinci başlatmayı ve
  "bitti mi?" sorusunu gizler (koltuk 6); D8'in iki-okuyucu testi `f()`'yi "bitene dek bekler" diye okur. `start` bir kelime.
- **Koltuk 2 ve 8 (`flow fn`):** "Okuyan imzadan bilsin." Ret: çıkarım hover + rapor + E-M1-01 ile aynı bilgiyi verir;
  imza kelimesi `wait` eklenince/silinince iki yerde düzeltme ister. Sınav metni `flow fn` → `fn` (tek satır).
- **Koltuk 6 (zorunlu `restart|ignore`):** "Varsayılan sessiz karardır." Ret: dolu yerde `none` dönmesi gözle görülür bir
  değerdir, hiçbir şeyi bozmaz, `--debug` günlüğe yazar; yeniden başlatma iki genel parçayla yazılır. İki kelime eklemek P0'a aykırı.
- **Koltuk 5 (aynı akış yeniden tetiklenince baştan):** Ret varsayılan olarak; yarıdaki kamera/diyalog sessizce kesilir.
  Ama `after` şekeri tam bu davranışı korur (bugünkü testler aynı kalır).
- **Koltuk 3 (tek örnek, adım globali):** Ret U9 ile bağlı; `max 1` akış da `uwstore` sütunu kullanır. Tek istisna: taşınan
  yereli olmayan `after`'ın sıfır genişlikli çerçevesi eski globalinde kalır (kayıt uyumu, U13).
- **Koltuk 1 kör (`task[16]`, `-> task`):** kendisi bıraktı; `max N` tek sınır kelimesi.

## 6. Açık kalan (yalnız oyun deneyiyle)
| Deney | Ne gözlenir | Sonuca göre |
|---|---|---|
| W1 görevde oyun saati (G5) | görevde 60 sn bekle, `store_current_hours` değişiyor mu | değişiyorsa W-M1-01 kalkar ve görev-saatli olmayan `hours` durumu görev-bağlı sayılmaz; değişmiyorsa uyarı kalır |
| W2 basit tetik görevde koşar mı | aralık 0 basit tetikte sayaç artır, görevde ve haritada oku | koşmuyorsa görev bitişi = harita adımlayıcısının ilk turu (yukarıdaki); koşuyorsa bitiş `ti_before_mission_start`'ta (sonraki görev) + `h.running` görev-bağlı satırda `$uw_in_mission` sınar (belgeli sınır) |
| W3 aralık 0 haritada sıklık/maliyet | 16 örnek × 5 durum, harita FPS | düşüşü >%2 ise harita adımlayıcısı `wait until`/olay yoksa saatlik dağıtıcıya katlanır |
| W4 kayıt (S1 + Deney 7) | haritada `wait 2 days` bekleyen kayıt; (a) aynı kodla yükle, (b) durum ekleyip yükle | (a) kalan süre doğru, (b) iptal günlüğü; (b) bozuksa kuşak denetimi yükleme anında değil her adımda zaten — sonuç yalnız günlük metnini değiştirir |
| W5 D-1 oyunda | veda ortasında görevden çık, tekrar gir | baştan oynar (`said_goodbye` modcu seçimi); oynamazsa iptal yolu hatalı → hata kaydı |

## 7. Uygulama adımları (durak D; B0 UIR'si ve U9 `uwstore` hazır olunca)
1. `uw_core/src/parse.rs`: `wait`/`until`/`start`/`event`/`emit`/`max`/`flow`; `cancel` ve `after … as` eski biçim hatası.
   Test: ayrıştırma altın testi + kapalı kelime sözleşme testi (U12) güncellenir.
2. `uw_core/src/check.rs`: akış çıkarımı (çağrı grafiği üstünde sabit nokta), E-M1-01/02/05/06/08, `flow` türü ve yöntemleri,
   bağlam analizi (başlatma yerleri: görev/harita/karışık) → E-M1-04, W-M1-01. Test: her hata için `tests/` vakası (dosya:satır:sütun).
3. `uw_core/src/flow.rs` (yeni): UIR'yi `wait` sınırında durumlara böl, canlılık → taşınan yereller, E-M1-03, `wait f()`
   açılımı, görev-bağlı bayrağı, parmak izi. Test: birim test (durum sayısı, taşınan küme), D-1 için beklenen durum tablosu.
4. `uw_core/src/lower/time.rs`: görev dağıtıcısına akış bölümü (kuşak sınaması, durum `try_begin` zinciri, `$uw_in_mission`),
   yeni `script_uw_flow_map` + aralık 0 basit tetik, `after` şekeri (sıfır genişlikli çerçeve = eski global), `time::report`'a
   akış satırları (saat, durum, `max`, maliyet). `lower/mod.rs` `detached_block` yalnız `every` için kalır. Test: bugünkü
   `after`/`every` davranış testleri değişmeden geçer; üretilen işlem dökümü altın testi.
5. `uw_core/src/lower/` olaylar: `event`/`emit` (sıralı `call_script`), `wait olay` gizli dinleyicisi (U11 olay–tablo eşlemesine
   bağlı). Test: iki dinleyicinin import sırası; `when` süzgeci.
6. `uw_cli` kilit modülü: `flows.lock` oku/yaz/yalnız büyüt, kuşak artışı, kayıt etkisi raporu satırı. Test: gövde değişince
   `gen` sabit, durum değişince +1; silinen akış `retired`; iki derleme bayt aynı (U14).
7. `uw_sim` (U14): durum makinesi, iki saat, iptal, bayat tutamaç, kuşak iptali, görev bitişi oyunsuz sınanır.
   Sonra oyun: W1–W5 `docs/CHECKUP.md` kuyruğuna; D-1/D-2/D-3 sınavları "geçti" yalnız oyunda.
