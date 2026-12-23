# YalqunDB performans ölçümleri

22 Aralık 2026. Windows x64, Rust 1.85 release, Python 3.13.1 ve NumPy 2.2.6. İlk sürüm ve önceki Phase 2 koşuları aşağıda korunuyor. Bu bölüm son doğrulanmış derlemenin ölçümlerini içeriyor.

## Son ölçümler

| İş yükü | Örnek | p50 µs | p99 µs | Toplam ek durum bloğu |
|---|---:|---:|---:|---:|
| Python p10, önbelleksiz, 256 RID | 200 | 466,4 | 896,2 | 51.200 |
| Python p10, sıcak | 200 | 63,7 | 74,5 | 0 |
| Aynı ifadeyi paylaşan diğer sorgu | 200 | 64,1 | 82,8 | 0 |
| Stored | 200 | 59,8 | 84,2 | 0 |
| Virtual | 200 | 151,3 | 205,9 | 0 |
| Adaptive | 200 | 207,5 | 570,2 | 0 |
| Kısmi indeks, 512 RID | 200 | 25,7 | 41,0 | 0 |
| Aynı koşulla tam tarama | 200 | 135,8 | 198,6 | 0 |
| 64 MiB, önbelleksiz nokta sorgusu | 100 | 267,8 | 386,5 | 6.400 |
| 64 MiB, sıcak nokta sorgusu | 500 | 11,0 | 15,0 | 0 |
| 64 MiB, en yüksek bit için Z marjinali | 10 | 29.184,5 | 32.615,6 | 81.920 |
| Üç okuma ve bir yazma, aynı tanıtıcı | 100 | 1.590,4 | 4.397,5 | 19.200 |
| Üç bağımsız okuyucu ve bir yazıcı | 100 | 646,2 | 1.622,4 | 19.200 |

256 RID için Rust sorgusunun medyanı önbelleksiz 457,1 µs ve sıcak 53,6 µs. Python tarafından yapılan aynı sonuç biçimindeki SQLite okuması 85,9 µs ve NumPy hesabı 22,7 µs. SQLite hazır olasılıkları okur. NumPy bellekte çalışır. Bu değerlerle yazma veya dayanıklılık sıralaması yapılamaz. Bu küçük ifadede adaptive, virtual alandan daha uzun sürdü.

### 64 MiB veri ve eşzamanlılık

64 adet 16 qubit complex128 vektör kullanıldı. Her biri 256 genlikli 256 blok içerir. İlk nokta sorgusu her satır için bir blok, toplam 262.400 segment baytı istedi. Rust 267 tahsis çağrısında 290.180 bayt istedi. Aynı aralıkta PhysicalDrive0 okuma farkı 0 bayttı. Önbelleksiz Z marjinali her vektörün yarısını okudu. On çağrı sırasında aygıt 65.536 okuma baytı bildirdi.

Her eşzamanlılık örneği dört çalışanın dağıtılması ve sonuçların alınması dahil bir grup süresidir. Üç okuma, güncellenmeyen durumları sorgular. Yazıcı ayrı bir skaler alanı değiştirir ve WAL'ı eşitler. Her iki koşuda da ifade önbelleği kapalıdır. Okuyucu oluşturma süreye dahil değildir. Bağımsız okuyucuların sayaçları `reader_state_reads` ve `reader_bytes_read` alanlarındadır. Anlık görüntü eski veriyi görür. Güncel yazmayı hemen görmesi gereken işler için aynı semantik geçerli olmaz.

Sekiz değiştirme ve bir geri alma sonrasında `compact_into` ile üç kopya oluşturuldu. Medyan 206,2 ms. Segment 76.620.800 bayttan 67.174.400 bayta, WAL 15.124 bayttan 9.362 bayta indi. Toplam dosya boyutunun ham vektör boyutuna oranı 1,142'den 1,001'e düştü. Üç kopya açıldı ve süzülen RID'ler ile skaler alanlar kaynakla karşılaştırıldı. Kaynak dosyaların boyutları değişmedi.

### Ölçüm sınırları ve tekrarlama

`state_reads` motorun okuduğu genlik bloklarını, `bytes_read` dosya arayüzünden alınan segment ve işaretçi baytlarını, `process_read_bytes` işletim sisteminin süreç için saydığı okumaları verir. `device_io` tüm süreçlerin aygıt trafiğidir. İşletim sistemi önbelleği temizlenmedi. Arka plan trafiği ve ertelenen yazmalar cihaz sayaçlarını etkiler. Aygıt farkı tek bir sorguya yüklenemez. Sayaç erişilemezse aygıt kaydı bulunmaz. CPU süresi süreç genelindedir. Tepe bellek süreç boyunca görülen en yüksek değerdir. Rust tahsis toplamları serbest bırakmaları düşmez. Düşük örnek sayılarında p99,9 en yüksek örneğe karşılık gelebilir. Sonuçlar tek makinedeki birer koşuyu gösterir.

Proje kökünde README'deki release kurulumu sonrasında PowerShell ile yeniden çalıştırabilirsiniz.

```powershell
$env:YALQUN_BENCH_OUTPUT = "bench/final_comparison.json"
$env:YALQUN_PHASE2_OUTPUT = "bench/final_phase2.json"
$env:YALQUN_SNAPSHOT_OUTPUT = "bench/final_snapshot.json"
$env:YALQUN_CONTINUATION_OUTPUT = "bench/final_continuation.json"
.venv/Scripts/python bench/large.py
.venv/Scripts/python bench/run.py
.venv/Scripts/python bench/phase2.py
.venv/Scripts/python bench/snapshot.py
.venv/Scripts/python bench/continuation.py
cargo run --release --example bench -q | Set-Content -Encoding Ascii bench/final_rust.csv
```

Ham ölçümleri [büyük vektör ve eşzamanlılık](bench/final_large.json), [açılış ve tarama](bench/final_comparison.json), [Python ve referanslar](bench/final_phase2.json), [snapshot](bench/final_snapshot.json), [grafik ve indeks](bench/final_continuation.json) ve [Rust](bench/final_rust.csv) dosyalarında bulabilirsiniz. Rust CSV son sütunu her aygıt için ad, okunan ve yazılan baytları sırasıyla verir.

---

## Önceki beş sürücülü koşu

| İş yükü | Kayıt | p50 µs | p99 µs | Ek durum bloğu |
|---|---:|---:|---:|---:|
| Python p10, önbelleksiz | 256 | 457,3 | 773,6 | 51.200 |
| Python p10, sıcak | 256 | 66,3 | 112,7 | 0 |
| Python ortak ifade, sıcak | 256 | 65,4 | 117,7 | 0 |
| Stored | 256 | 60,5 | 103,9 | 0 |
| Virtual | 256 | 149,2 | 166,6 | 0 |
| Adaptive | 256 | 205,3 | 255,2 | 0 |
| Kısmi indeks | 512 | 25,0 | 37,6 | 0 |
| Aynı koşul, tam tarama | 512 | 132,0 | 231,6 | 0 |
| Üç kullanım, önbelleksiz ifade grafiği | 512 | 1.193,6 | 1.949,5 | 51.200 |
| İç içe ROBDD | 512 | 346,9 | 529,5 | 0 |
| Seyrek 40 qubit gözlem | 512 | 169,7 | 233,7 | 0 |
| Sıcak aralık indeksi | 1.024 | 32,6 | 59,5 | 0 |
| Aynı eşikle sıcak tarama | 1.024 | 99,8 | 193,6 | 0 |

Blok sayıları ölçüm aralığının toplamıdır. p10 ve kısmi indeks 200 çağrı, ifade grafiği 100 çağrı, 1.024 kayıtlı sıcak koşu 1.000 çağrı içerir. İlk p10 sorgusu 256 blok okudu. Sıcak çağrılarda 51.200 önbellek isabeti vardı. Üç kullanımda kayıt başına tek hesap ve iki paylaşım görüldü. 102.400 tekrar önlendi. Kısmi indekste ilk koşul 64 RID seçti, parametreli son koşul 52 satır bıraktı. Bu çıktının ayrı Python tracemalloc denemesinde tepe 4.476 bayttı. Rust tahsisleri bu sayıya dahil değildir.

Python'dan eşdeğer sonuç üreten SQLite stored okumasının medyanı 85,8 µs, bellekte NumPy hesabının 22,9 µs oldu. Toplam dosya boyutu ham vektörlerin 5,15 katıydı. Bu oranda katalog sürümleri ve WAL da var. Tek bir makinedeki farklı kalıcılık ve bellek koşulları genel hız sıralaması için yeterli değildir. Adaptive bu küçük işlemde virtual alandan daha pahalı kaldı.

Rust üzerinden 256 RID için önbelleksiz p50 443,9 µs, sıcak p50 41,5 µs. Dizin kopyası medyan 2.197,6 µs, kopyayı açma, sorgu ve doğrulama medyan 22.015,2 µs.

### Tekrarlama

Proje kökünde README'deki release kurulumundan sonra aşağıdaki PowerShell komutlarını çalıştırın.

```powershell
$env:YALQUN_BENCH_OUTPUT = "bench/current_comparison.json"
$env:YALQUN_PHASE2_OUTPUT = "bench/current_phase2.json"
$env:YALQUN_SNAPSHOT_OUTPUT = "bench/current_snapshot.json"
.venv/Scripts/python bench/run.py
.venv/Scripts/python bench/phase2.py
.venv/Scripts/python bench/snapshot.py
.venv/Scripts/python bench/continuation.py
cargo run --release --example bench -q | Set-Content -Encoding Ascii bench/current_rust.csv
```

Ham veriler [önceki motorla ortak yük](bench/current_comparison.json), [Python ve referanslar](bench/current_phase2.json), [snapshot](bench/current_snapshot.json), [ifade ve indeks](bench/continuation.json) ve [Rust](bench/current_rust.csv) dosyalarında. Dosyalarda p95 ve p99,9 da bulunur. 1.000 örnekten az koşularda p99,9 en yüksek ölçüme denk gelebilir.

`state_reads` mantıksal durum bloklarını, `bytes_read` segment okuyucusunun aldığı baytları, `process_read_bytes` işletim sisteminin süreç için bildirdiği okuma miktarını sayar. Son sayaç başka dosya işlemlerini de kapsayabilir. Önbelleksiz p10'da süreç 3.481.600 bayt bildirdi. Aygıta ulaşan istek miktarı bu sayaçlardan çıkarılamaz.

---

## Önceki Phase 2 koşusu

22 Aralık 2026, Windows 11 x64, Rust 1.85 release, CPython 3.13.1, NumPy 2.2.6. Her çalıştırma yeni bir geçici veritabanı kurar. İlk rapor [arşivde](docs/report.md). Yeni sonuçlar [aynı iş yükü](bench/phase2_comparison.json), [Python ayrıntıları](bench/phase2_results.json) ve [Rust CSV](bench/rust.csv) dosyalarındadır.

## Tekrarlama

```powershell
$env:YALQUN_BENCH_OUTPUT = "bench/phase2_comparison.json"
.venv/Scripts/python bench/run.py
.venv/Scripts/python bench/phase2.py
.venv/Scripts/python bench/snapshot.py
cargo run --release --example bench -q | Set-Content -Encoding Ascii bench/rust.csv
```

Önce README'deki release kurulumunu uygulayın. `bench/run.py` çıktı ortam değişkeni verilmezse ilk raporun dosyasını günceller.

## Aynı 1.024 kayıt, %12,5 seçicilik

| Durum | İşlem | Önceki p50 µs | Phase 2 p50 µs | Phase 2 p99 µs |
|---|---|---:|---:|---:|
| Yeniden açılış | Tarama | 5.592,8 | 5.247,3 | 9.763,2 |
| Yeniden açılış | İndeks | 5.184,3 | 5.287,7 | 7.522,7 |
| Yeniden açılış | Eşik | 14.329,0 | 14.150,9 | 19.836,9 |
| Sıcak | Tarama | 255,6 | 94,4 | 146,8 |
| Sıcak | İndeks | 64,8 | 29,7 | 74,5 |
| Sıcak | Eşik | 251,5 | 238,4 | 881,5 |

Soğuk ölçümde 200 kez motor yeniden açılır. Dosya önbelleği temizlenmez. Sıcak ölçümde 1.000 işlem yapılır. İki sürümde de tek motor, seri işlemler ve eşitlenen delta WAL kullanılır. İki sürüm farklı zamanlarda çalıştırıldı. Denetimli bir donanım karşılaştırması yapılmadı.

## 256 kayıt, tüm kayıtlar eşleşiyor

| Python üzerinden iş yükü | p50 µs | p99 µs | Toplam durum bloğu |
|---|---:|---:|---:|
| Önbelleksiz p10 | 454,5 | 667,4 | 51.200 |
| Isıtılmış p10 | 62,7 | 127,2 | 0 |
| Ortak ifadeli diğer sorgu | 64,4 | 131,6 | 0 |
| Adaptive alan | 269,8 | 357,3 | 0 |
| Virtual alan | 217,8 | 509,8 | 0 |
| Stored alan | 57,8 | 67,8 | 0 |
| Eşik güncelleme | 233,1 | 445,0 | 0 |
| Bağlamsal güncelleme | 238,5 | 962,5 | 0 |
| SQLite kalıcı olasılık okuma | 89,9 | 146,6 | Uygulanmaz |
| Bellekte NumPy hesabı | 23,2 | 44,9 | Uygulanmaz |

İlk p10 çağrısı 256 blok okudu. Isıtma sonrası 200 sorgunun her birinde 256 isabet görüldü. Bu küçük ifadede adaptive alanın anahtar üretme maliyeti virtual alandan yüksek. NumPy kalıcılık sağlamaz. SQLite okuma karşılaştırması aynı sonucu kalıcı bir sütundan üretir. Motorlar arası yazma veya dayanıklılık üstünlüğü çıkarılamaz.

Python ham sonuçlarında dinamik kayıt (10 örnek), bağlam indeksi, çakışma, dört kilitli çağrıdan oluşan grup ve açılış dahil kurtarma (50 örnek) da vardır. Kalan senaryolar 200 örnek. İstatistiklerde p95, p99, p99.9, süre toplamından işlem/sn, süreç CPU süresi, süreç boyunca tepe RAM, dosyadan istenen baytlar ve WAL değişimi verilir. p99.9 küçük kümelerde en yüksek örnektir. Son dosya toplamı ham vektörlerden 5,15 kat büyük. Bu oran tüm katalog sürümlerini ve iş yükünün birikmiş WAL'ını da içerir.

Rust örneği yoğun ve seyrek tek genlik erişimini 256 erişimlik gruplarda, veritabanını ise 256 RID sorgusu başına ölçer. Sıcak sorgu p50 49,2 µs, önbelleksiz 462,8 µs. Fiziksel aygıt baytları ve çağrı başına bellek tahsisleri ölçülmedi.

## Dizin kopyası

[Snapshot deneyinde](bench/snapshot.json) 256 kayıt için 50 ayrı kopya alındı. Kopyalama p50 2.228,6 µs oldu. Kopyayı açma, sorgulama, bir genlik doğrulama ve kapatma birlikte p50 21.312,6 µs sürdü. Dosya kopyalama blok okuyucusundan geçmediği için bu işlemde state_reads sayacı toplam kopyalama trafiğini göstermez. Sıfır blok okuması sıfır sistem I/O'su anlamına gelmez.
