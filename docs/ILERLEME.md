# İlerleme standardı (yüzde nasıl hesaplanır)

> **2026-12-11 güncellemesi:** Bu sayfa eski (betik-temelli) standardın kaydıdır.
> Geçerli standart [`docs/bilgi/ilerleme-yuzdesi.md`](bilgi/ilerleme-yuzdesi.md)'dir
> (ağırlıklı durak payı + kanıt merdiveni; son resmî başlık %34,6, çekirdek %64,1 — 2026-12-10 W8-7 yeniden denetimi).
> Betik (`progress.cmd`) ham kutu sayımı için yaşamaya devam eder.

Yüzdeyi **kimse tahmin etmez**: ne Claude, ne başka bir yapay zekâ. Tek kaynak `docs/ROADMAP.md`'deki kutulardır;
hesabı bir betik yapar, herkes aynı sayıyı görür.

## Bakmak için
- Çift tıkla: kökteki `progress.cmd` (durak tablosu + v1 ve çekirdek yüzdesi).
- Terminalde: `pwsh assets/readme/make-progress.ps1` · README grafiğini de yenilemek için `-Svg` (ya da `ilerleme svg`).

## Kural (v2: başlık sayı = test edilmiş iş)
1. **Durak** = `## <ID> — başlık` ve en geç 2 satır altında `<!-- ilerleme: ağırlık=W kapsam=çekirdek|v1 -->`. İşaretsiz durak hesaba girmez, betik uyarır.
2. **Madde grubu:** `- [ ] **B2.1 ...**` maddesinin kimliği `B2.1`'dir; `B2.1k Kalan` gibi parçalar aynı gruba girer. Grubun doluluğu = işaretli parça ÷ tüm parça (bölmek yüzdeyi şişirmez, 1 biten + 1 kalan = %50).
3. **Büyüklük (isteğe bağlı):** maddenin ilk satırına `[iş=3]` yazılırsa o grup 3 birim sayılır; yazılmazsa 1.
4. **İki seviye:** *İddia* = kutu işaretli. *Test edilmiş* = kutu işaretli **ve** grubun metninde `Test:`, `tests/` ya da `golden` geçiyor. Kanıtsız `[x]` yalnız iddiaya yazılır.
5. **Durak puanı** = grupların (büyüklük payıyla) doluluk toplamı. Maddesi yazılmamış durak %0 ve "yazılmamış" diye listelenir.
6. **v1 %** = Σ(ağırlık × durak puanı) ÷ Σ ağırlık; **çekirdek %** = aynısı yalnız `kapsam=çekirdek`. Başlık sayı test edilmiş olandır, iddia yanında yazılır.
7. **Kapsam** = ağırlığın ne kadarı maddeye dökülmüş durakta (yüksek değilse yüzde iyimser olabilir).
8. Madde ya kapanır ya bölünür: biten kısım `[x]`, kalan iş `**<ID>k Kalan (<ID>):**`.

Çıktı: `v1 = %X (iddia %Y)   çekirdek = %A (iddia %B)   kapsam: %C ağırlık maddeye dökülmüş`.

## Neden bozulmaz
- Madde eklemek yalnız o durağı etkiler; bölmek yüzdeyi şişirmez; ağırlıklar duraklar arası oranı sabit tutar.
- Test yazmadan kutu işaretlemek başlık sayıyı artırmaz: önce kanıt, sonra yüzde.
- Ağırlığı değiştirmek yalnız iş tahmini gerçekten değişince ve sahibinin onayıyla olur.
