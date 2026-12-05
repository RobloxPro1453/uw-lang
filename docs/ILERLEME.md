# İlerleme standardı (yüzde nasıl hesaplanır)

Yüzdeyi **kimse tahmin etmez**: ne Claude, ne başka bir yapay zekâ. Tek kaynak `docs/ROADMAP.md`'deki kutulardır;
hesabı bir betik yapar, herkes aynı sayıyı görür.

## Bakmak için
- Çift tıkla: kökteki `ilerleme.cmd` (durak tablosu + v1 ve çekirdek yüzdesi).
- Terminalde: `pwsh assets/readme/make-progress.ps1` · README grafiğini de yenilemek için `-Svg` (ya da `ilerleme svg`).

## Kural (değişmez kısım)
1. **Durak** = `## <ID> — başlık` ve hemen altında `<!-- ilerleme: ağırlık=W kapsam=çekirdek|v1 -->` satırı.
   Ağırlık = durağın tahmini iş büyüklüğü (oturum sayısı). Satırı olmayan başlık hesaba girmez, betik uyarır.
2. **Durağın dolu payı** = o durağın `- [x]` maddeleri ÷ tüm `- [ ]` + `- [x]` maddeleri. Maddesi henüz yazılmamış durak %0.
3. **v1 %** = Σ(ağırlık × pay) ÷ Σ ağırlık (bütün duraklar, S'den R'ye). **Çekirdek %** = aynı hesap, yalnız `kapsam=çekirdek`.
4. Madde ya kapanır (`[x]`) ya bölünür: biten kısım `[x]`, kalan iş `**<ID>k Kalan (<ID>):**` yeni madde. "Kısmen" notlu açık
   madde bırakılmaz (`.evrim/otonom/KARARNAMELER.md`).

## Neden bozulmaz
- Yeni madde eklemek yalnız o durağın payını düşürür (dürüst: iş büyüdü); başka durağı ve ağırlıkları etkilemez.
- Yeni durak eklemek = başlık + ilerleme satırı yazmak; betik değişmez. Ağırlıklar duraklar arası oranı sabit tutar, böylece
  ayrıntısı az yazılmış geç duraklar (E–R) yüzdeyi şişirmez: %60 dediğimizde gerçekten işin %60'ı biter.
- Ağırlığı değiştirmek yalnız bir duraktaki iş tahmini gerçekten değişince ve sahibinin onayıyla olur (commit'te gerekçe).
