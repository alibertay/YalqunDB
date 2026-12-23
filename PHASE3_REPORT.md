# YalqunDB · Phase 3 doğrulama raporu

> Bu ilk çalışmanın ardından [ek doğrulama ve yeni paketler](PHASE3_FOLLOWUP.md) tamamlandı. Aşağıdaki sayılar önceki çalışmaya aittir.

22 Aralık 2026 · Windows x64 · Dahili çalışma  
Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.

**Karar** — Yerel deneyler tamamlandı. Üretime geçiş için güç kaybı, diğer işletim sistemleri ve ölçümler arası gecikme değişkenliği açık konular. Mevcut sürümde aynı ifade iki kayıtlı sorgu arasında yeniden kullanıldı. 1 GiB yoğun veride tek bir genlik için motor bir blok istedi. Sıcak sorgunun son paketle ilk p50 değeri 64,3 µs ile başlangıç ölçümüne eşitti. Aynı sürüm içinde önbellek ve kısmi indeks için kazanım ölçüldü. Sürümler arası genel bir hız artışı gösterilemedi.

[İş bazında kanıt ve Phase 2 envanteri](PHASE3_PROGRESS.md) · [Komutlar](benchmarks/README.md) · [Kalıcı biçim](FORMAT.md) · [Kurtarma](RECOVERY.md)

## Kaynak ve ortam

Proje kökü `./`. Tam yerel yol `benchmarks/raw/baseline.json` içinde kayıtlıdır. Başlangıç ve son durumda yerel Git geçmişi boş. Otomatik ekleme, commit, uzak gönderim ve paket yayını yapılmadı. Ölçüm dosyaları, geçici veritabanları ve derleme ürünleri Git dışında. Kaynak kimliği, ölçüm betiğinin kapsadığı dosya adları ile SHA-256 özetlerinin sıralı JSON çıktısından hesaplandı. Dosya listeleri farklı olduğu için özetler iki ayrı anı tanımlar. Başlangıç kaynağının tam arşivi yok.

| Kayıt | SHA-256 |
|---|---|
| Başlangıç | `f798f12f3724993787f97aa73138cd885dba9810fd29fe23d0a2af9b918f4a5c` |
| Son ölçüm | `3a2a46606c0acee4c5bb374f9564e8e37fc173ec704baac2b22657d01ed4f196` |
| Değişmeyen Cargo.lock | `9829878e2bc7445fd556dca41eb8f15d8de55b82afc96b929af5a6dd656a5547` |

Windows 11 10.0.26300, AMD64 Family 25 Model 117, 8 çekirdek ve 16 mantıksal işlemci. RAM 33620348928 B. İlk ölçümde boş disk 221908303872 B. Rust ve Cargo 1.85.0 MSVC, CPython 3.13.1, maturin 1.16.0, NumPy 2.2.6, pytest 8.3.4 ve psutil 7.2.2. Rust testleri debug profili, ölçümler release. Sabit örnekli tarihsel yüklerde rastgele seed kullanılmadı. Ölçek, optimizasyon ve adaptive deneylerinde 20261222 kullanıldı. İşletim sistemi dosya önbelleği boşaltılmadı. Okuma maliyetleri motorun kendi önbelleği açısından yorumlanmalıdır.

Ham dosya adları `benchmarks/raw/` altındadır. `baseline.json` ve `final.json` başlama zamanı, makine, Git durumu, bağımlılık ve dosya bilgilerini içerir. `commands.json` beş ölçüm sürücüsünü ve çıkış kodlarını kaydeder. `bench.log` konsol çıktısıdır. İlk geliştirme turunun ölçümleri yerel `before-hermitian/` altında ayrı saklanır. Windows PowerShell'in stderr için eklediği NativeCommandError üst bilgisi tek başına başarısızlık göstergesi değildir.

## Kontroller ve kapsam

| Deney | Sonuç | Kanıt |
|---|---|---|
| Değişiklik öncesi | 58 Rust ve 20 Python geçti | `phase2-rust.log`, `phase2-python.log` |
| Phase 2 gereksinim eşlemesi | 29 başlığın 8'i test edilen kapsamda tam, 21'i kısmi. Tamamı eksik veya doğrulanamayan başlık yok. Alt gereksinimlerin sınırları ayrı yazıldı. | [Envanter](PHASE3_PROGRESS.md) |
| Rust son durum | 73 geçti, 0 başarısız. fmt, ek rustfmt kontrolü, tüm hedeflerde clippy -D warnings ve release derlemesi geçti. | `check.log` |
| Temiz wheel | 22 geçti, Cirq ve Qiskit içe aktarma adımlarında 2 test atlandı | `check.log`, `pytest.xml`, `wheel-env.txt` |
| İsteğe bağlı çerçevelerle aynı testler | 24 geçti, atlanan yok. NumPy 2.5.5, Qiskit 2.6.3, cirq-core 1.8.0, PennyLane 0.45.1 | `full-python.xml`, `full-python.log`, `frameworks.json` |
| CI | Yalnız Windows yerel. Linux, macOS ve GitHub Windows işleri çalıştırılmadı. | [Matris](.github/workflows/check.yml) |

İki Python çalıştırması aynı testleri içerir. Sayılar toplanmaz. Ortak fixture YQ01 ve YQ02 veritabanı baytlarını içerir. Sağdaki bit q[0] kabul edilir. Ters etiket ve değiştirilen blok kontrolü ilgili hatayı vermeden geçemez.

## Aynı sonuçlar için karşılaştırmalar

Süreler mikrosaniye cinsinden p50. Her hücrede önce pay, ardından payda ve oran gösterilir. İddialar kabul sınırı olarak kullanılmadı. `bench/final_phase2.json`, `bench/final_continuation.json` ve `bench/final_large.json` arşivdeki özgün karşılaştırmalardır. Aynı Python sürücülerini `benchmarks/compare.py` üzerinden çağırdım. Yerel kayıtların önekleri sırasıyla `baseline`, `current`, `repeat2` ve `repeat3`. Her önek için `-phase2.json`, `-index.json`, `-large.json` dosyalarında örnek sayısı, p50/p95/p99/p99,9, işlem/s, CPU ve sayaçlar var.

| Koşu | Önbelleksiz / sıcak | Tarama / kısmi indeks | Seri grup / snapshot grubu |
|---|---:|---:|---:|
| Arşiv | 466,4 / 63,7 = 7,32× | 135,8 / 25,7 = 5,28× | 1590,4 / 646,2 = 2,46× |
| Başlangıç | 471,9 / 64,3 = 7,34× | 131,3 / 25,4 = 5,17× | 1547,0 / 638,3 = 2,42× |
| Phase 3 ilk | 461,8 / 64,3 = 7,18× | 138,4 / 26,2 = 5,28× | 1709,0 / 611,2 = 2,80× |
| Phase 3 ikinci | 470,8 / 62,7 = 7,51× | 144,1 / 26,0 = 5,54× | 1569,9 / 635,4 = 2,47× |
| Phase 3 üçüncü | 472,3 / 66,4 = 7,11× | 144,1 / 27,1 = 5,32× | 1731,1 / 579,3 = 2,99× |

- 256 eşit genlikli kayıt üzerinde 200 sorgu aynı RID listesini döndürür. Önbelleksiz sorgular 51.200 blok istedi. Isınmış sorgular 0 ek blok istedi. 64 MiB iş yükünde de 500 sıcak çağrı 0 ek blok istedi.
- Kısmi indeks 512 kayıt içinden `448 ≤ x < 500` olan aynı 52 RID'yi döndürür. Her yol 200 defa ölçüldü.
- Grup süresi 64 MiB üzerinde üç okuma ve bir eşitlenmiş skaler commit içerir. Her yol 100 grup, 19.200 blok ve 4.592 WAL baytı üretti. Snapshot okuyucuların blokları `reader_state_reads` altında ayrıca sayılır. Değiştirilen skaler filtreye katılmaz.
- Sıcak sorgunun yeni p50 değerlerinin aralığı 62,7–66,4 µs. Başlangıç p50 değeri 64,3 µs idi. Hermit akışı eklenmeden hemen önceki üç geliştirme koşusunda aynı ölçüm 99,1–175,8 µs aralığındaydı. Önceki ara sürüm ayrı arşivlendi. Sistem yükü ve frekansı sabitlenmedi. Farkın ne kadarının kod değişikliğinden geldiği ölçülmedi. Aynı makinede eski ve yeni ikiliyi dönüşümlü çalıştırmak bir sonraki performans kontrolü olmalı. Bellekteki NumPy ve önceden hesaplanmış SQLite sonuçları kalıcılık açısından eşdeğer olmadığından bu tabloda hız oranına dönüştürülmedi.

## Kompakt kopya

64 × 1 MiB canlı vektör, sekiz değiştirme ve bir iptal edilmiş yazma. Kaynak boyutu her denemede sabit kaldı. Üç kopya yeniden açıldı ve sorgu sonuçları karşılaştırıldı. Bu işlem erişilemeyen blokları yeni kopyaya taşımaz. Yerinde sıkıştırma yapmaz. Eski ve yeni dizin diskte birlikte bulunduğu sürece toplam alan artar.

| Koşu | Kaynak B | Kopya B | Tasarruf B / kaynak | Kopya p50 ms | 3 kopya toplam CPU ms |
|---|---:|---:|---:|---:|---:|
| Arşiv | 76635924 | 67183762 | 9452162 / 76635924 = %12,33 | 206,18 | 531,25 |
| Başlangıç | 76635924 | 67183762 | 9452162 / 76635924 = %12,33 | 205,57 | 531,25 |
| Phase 3 ilk | 76635948 | 67183786 | 9452162 / 76635948 = %12,33 | 232,62 | 578,12 |
| Phase 3 ikinci | 76635948 | 67183786 | 9452162 / 76635948 = %12,33 | 231,06 | 578,12 |
| Phase 3 üçüncü | 76635948 | 67183786 | 9452162 / 76635948 = %12,33 | 245,86 | 671,88 |

Yeni dosya toplamları her dizinde 24 B manifesti de içerir. İlk Phase 3 kopyasında segment 76.620.800 B'den 67.174.400 B'ye, WAL 15.124 B'den 9.362 B'ye indi. Arşivdeki %12,3 iddiası yuvarlanmış değerdir.

## Önbellek doğruluğu

`cache.json` iki RID, 128 giriş ve indeks kullanılmayan iki sorgunun kayıtlarını içerir. İki sorgu aynı sanal alanda `probability(state, |10>)` hesaplar. Referans motor tarama ve referans modunda, kapasite sıfırla yürütülür. Her adımda RID ve değerler karşılaştırıldı. İkinci işlev sürümünde yalnız gövde değiştirildi.

| Adım | Genlik bloğu | Miss | İsabet | Segment B | Aygıt okuma B | Süre µs |
|---|---:|---:|---:|---:|---:|---:|
| cold | 2 | 2 | 0 | 136 | 0 | 46,5 |
| repeat | 0 | 0 | 2 | 0 | 0 | 4,0 |
| shared | 0 | 0 | 2 | 0 | 0 | 4,1 |
| threshold | 0 | 0 | 2 | 0 | 0 | 8,4 |
| replacement | 1 | 1 | 1 | 68 | 0 | 14,8 |
| pending | 1 | 1 | 1 | 68 | 0 | 23,5 |
| rollback | 2 | 2 | 0 | 136 | 0 | 13,7 |
| X | 2 | 2 | 0 | 136 | 0 | 19,6 |
| Y | 2 | 2 | 0 | 136 | 0 | 8,9 |
| Q | 2 | 2 | 0 | 136 | 0 | 7,8 |
| function_v2 | 2 | 2 | 0 | 136 | 0 | 16,8 |

Yeni eşik filtreyi değiştirdi ve olasılıklar korundu. Bir durum güncellemesi yalnız bir miss üretti. Geçici değer sabit okuyucuya sızmadı. Rollback yerel önbelleği temizledi, iki kayıt yeniden hesaplandı. Aygıt sütunu Windows'un PhysicalDrive0 için bildirdiği tüm sistem farkıdır. Tek sorgunun fiziksel okuma miktarı ölçülemedi. Tablodaki sıfırlar aygıtın o aralıkta bildirdiği değerlerdir.

## Büyük vektörler

`scale.json` her işlem için ayrı bir release süreci ve bir zaman örneği içerir. complex128 genliklerin gerçek ve sanal kısımları bağımsız üretilip iki geçişte normalize edildi. Varsayılan 256 yerine 4.096 genlik ve 4 B CRC içeren blok seçildi. Çalışma tamponu bütçesi 131.080 B. Tam dosya boyutu WAL, segment ve manifest toplamıdır.

| Kübit | Mantıksal boyut | Dosyalar B | Oluşturma ms | Açma ms | Tek genlik µs | Z noktası µs | X ms | Y ms | Pauli X ms | Köşegen ms | Norm ms | Tam tarama başına blok | En yüksek tarama RSS B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 20 | 16 MiB | 16778502 | 28,737 | 0,748 | 48,800 | 43,900 | 5,332 | 5,983 | 5,253 | 7,356 | 4,335 | 256 | 5517312 |
| 24 | 256 MiB | 268452102 | 450,959 | 0,707 | 49,700 | 46,400 | 122,826 | 125,017 | 90,696 | 132,187 | 78,815 | 4096 | 5689344 |
| 26 | 1024 MiB | 1073807622 | 1785,946 | 0,662 | 49,100 | 53,400 | 435,411 | 370,845 | 435,541 | 1443,473 | 331,039 | 16384 | 5599232 |

Açılışta durum bloğu okunmadı. Her tek genlik ve Z noktası 65.540 B istedi. X, Y ve Pauli X hesapları en yüksek biti kullandı. Her biri vektörü bir kez taradı. En büyük tek tahsis 65.540 B. Süreç RSS değeri yürütülebilir kodu da kapsar. Toplam tahsis trafiği, CPU süresi ve aygıt trafiği ham dosyadadır. Çalışma tamponu bütçesi tüm sürecin üst sınırı değildir. Yetersiz tampon `Error::Budget` döndürür. Çok eksenli Z dışı marjinal, genel yoğun Hermit matrisi ve varyans yollarında hâlâ tam vektör gerekebilir. Yeni Rust `expectation_hermitian_stream` yolu sıralı alt üçgeni dış kaynaktan alır. Yoğun matris kurulmaz. Deneyde her boyut için ilk yarısı +1 ve ikinci yarısı −1 olan köşegen akıtıldı. Sonuç, vektörü üretirken bağımsız hesaplanan iki yarının olasılık farkıyla karşılaştırıldı. Tek seyrek köşegen girdisinin tek blok istediği, karmaşık katsayıların yoğun sonuçla uyuştuğu ve geçersiz girdi, akış hatası ve bütçe yetersizliğinin reddedildiği `external_hermitian_stream` testinde doğrulandı. Bu yeni yol operatör verisini veritabanına kaydetmez.

## Paralel okuma

`readers.json` için 8 × 16 MiB sabit faz ilişkili durum. Her turda okuyucuların motor önbelleği sıfırlandı. Tek sorgu süresi bariyerden sonra başlar. Toplam hız iş parçacığı oluşturma ve beklemeyi içerir. Okuyucu kurulum süresi ayrıca kaydedildi. Küçük örnek sayılarında p99 genellikle en yavaş çağrıdır.

| RID | İş | Okuyucu | Çağrı | Ortak hesap kullanılan çağrı | İşlem/s | p50 ms | p99 ms | Tepe RSS B |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| aynı | 32 toplam | 1 | 32 | 0 | 144,8 | 6,49 | 9,47 | 5689344 |
| aynı | 32 toplam | 2 | 32 | 16 | 334,7 | 5,97 | 7,02 | 5697536 |
| aynı | 32 toplam | 4 | 32 | 24 | 509,9 | 7,86 | 9,92 | 5693440 |
| aynı | 32 toplam | 8 | 32 | 28 | 685,0 | 11,76 | 12,65 | 5836800 |
| aynı | 8 / okuyucu | 1 | 8 | 0 | 202,7 | 4,70 | 5,55 | 5705728 |
| aynı | 8 / okuyucu | 2 | 16 | 8 | 209,9 | 9,71 | 11,31 | 5619712 |
| aynı | 8 / okuyucu | 4 | 32 | 24 | 359,0 | 8,41 | 15,38 | 5742592 |
| aynı | 8 / okuyucu | 8 | 64 | 56 | 635,1 | 12,24 | 13,89 | 5832704 |
| farklı | 32 toplam | 1 | 32 | 0 | 146,6 | 6,91 | 10,10 | 5632000 |
| farklı | 32 toplam | 2 | 32 | 0 | 132,0 | 15,01 | 17,30 | 5849088 |
| farklı | 32 toplam | 4 | 32 | 0 | 212,0 | 18,37 | 21,83 | 6107136 |
| farklı | 32 toplam | 8 | 32 | 0 | 239,2 | 30,34 | 39,99 | 6754304 |
| farklı | 8 / okuyucu | 1 | 8 | 0 | 190,3 | 5,06 | 5,80 | 5615616 |
| farklı | 8 / okuyucu | 2 | 16 | 0 | 133,3 | 14,96 | 16,20 | 5787648 |
| farklı | 8 / okuyucu | 4 | 32 | 0 | 188,8 | 21,45 | 24,16 | 6131712 |
| farklı | 8 / okuyucu | 8 | 64 | 0 | 281,4 | 26,14 | 34,22 | 6791168 |

En büyük kurulum isteği 7.296 B, iş parçacığı başına en büyük tahsis 65.540 B. Süreç tepe belleği bütün koşularda tek vektörden küçük kaldı. Sekiz okuyucuda aynı RID için sabit toplam 32 işin 28'i ortak hesaplamayı devraldı. 8.192 yerine 1.024 blok okundu. Farklı RID için paylaşım olmadı. Liderin hata döndürmesi ve panikle açılması ayrı test edildi. İptal API'si eklenmedi. `concurrent_snapshots_are_frozen_and_read_only` dört okuyucuya dokuz güncelleme sırasında aynı başlangıç sürümünü gösterdi. Bu doğruluk deneyi süre tablosundan ayrıdır.

## Matematik ve adaptive

Optimizasyon açık ve kapalı olarak 132 vektör ve iki veri sürümü NumPy ile karşılaştırıldı. İki örneğin Z dağılımı dört kez 0,25 iken q[1] X+ olasılıkları 1 ve 0 çıktı. Karmaşık fazlı Y+, Bell ortak örneklemesi, 10 ve 20 değerlerinden 15 beklentisi, eşik eşitliği, yaklaşık veri ve hata sırası sınandı. `cheap_first` yalnız hata üretmeyecek sade koşulları öne alır. `tests/optimized.rs` içinde aynı boş sonuç için iki koşul yerine bir koşul çalıştı. Karma tür dönüşümü ve yetersiz bellek hataları korunur. Bazlar arası çıkarım eklenmedi.

`adaptive.json` sabit ve maliyet tabanlı saklamayı aynı 65.536 B bütçe ve 256 girişle ölçer. Üç tekrar × 60 turun birleşik medyanı. Her turda 16 satır ve 8 kübit. Sık güncellenen grupta her turda tek dayanıklı işlem içinde tüm durumlar değişir. Sonuçlar NumPy ile kontrol edildi.

| Girdi | Politika | Okuma p50 µs | Yazma dahil p50 µs | Tekrar başına isabet | Üç tekrar CPU ms |
|---|---|---:|---:|---:|---:|
| sabit | fixed | 15,0 | 15,1 | 928 | çözünürlük altında |
| sabit | cost | 14,8 | 14,8 | 928 | çözünürlük altında |
| değişken | fixed | 113,3 | 4887,5 | 0 | 468,75 |
| değişken | cost | 118,5 | 4907,6 | 0 | 359,38 |

Windows süreç CPU sayacı sabit veri deneylerinde ölçülebilir fark bildirmedi. Bu sürelerin sıfır CPU tükettiği sonucuna varılamaz. Değişken veride maliyet tabanlı okuma medyanı 118,5 µs ile sabit politikanın 113,3 µs değerinden yüksekti. Maliyet politikası değişken verinin son profilinde 16 kez `churn` kararı verdi. Politika sırası dönüşümlüydü. Aynı isabet sayısı ve bazı tekrarlarda tersine dönen gecikme farkı nedeniyle tutarlı kazanç gösterilemedi. Varsayılan `Fixed` olarak kaldı. Sadece açıkça adaptive seçilen alanlar etkilenir.

## Dayanıklılık ve uyumluluk

YQ01 dizini eski biçimde okunup yazılır. YQ02 için sabit manifest, ayrı şema ve YQL sürümleri, çerçeve ve blok CRC kontrolleri kullanılır. Bilinmeyen zorunlu bit veya sürümde mevcut dosyalar değiştirilmez. `compact_into` kaynak dizini korur. Eski yazıcı yeni biçimi açmamalı.

- `faults.log` içinde 16 alt süreç çıkışı, kısa yazma, ENOSPC, EIO ve sync hatası olmak üzere 20 nokta var. Onayları üst süreç izledi. Kısa yazma tamamlandı. ENOSPC ve EIO sonrasında tek eski kayıt kaldı. Sync hatasında onayı belirsiz iki kayıt birlikte geri geldi. Onaylı veri kaybı, yarım işlem, çift uygulama veya indeks uyuşmazlığı görülmedi.
- Eski fixture dönüşümünde checkpoint eşitlemesinden sonra ayrı bir alt süreç durduruldu. Kaynak iki kez açıldı, dönüşüm yeniden denendi ve orijinal baytlar değişmedi. Ölçümün kesik WAL önekleri ve örneklemeli yazmanın kalıcı bağlamı sınandı. Salt örnekleme günlüğü değiştirmedi.
- Disk hataları test yazıcısında üretildi. Süreç çıkışı gerçek aygıt gücü kaybını kapsamaz. İzinli güç testi yapılmadı. [Prosedür](RECOVERY.md) ayrı donanım gerektirir. Windows'ta dizin girdisi kalıcılığı açık konudur. CRC, tamamen kaybolan son çerçeveyi bağımsız onay kaydı olmadan saptayamaz.

## Paket ve dahili pilot

- `target/package/yalqun-0.1.0.crate`, 94497 B, SHA-256 `a0c6058567189b746c83b195a77e1e91f0eb16129f003404bbfd3dface74c7a9`.
- `target/wheels/yalqun-0.1.0-cp313-cp313-win_amd64.whl`, 911603 B, SHA-256 `c2f1578cd3f8124cb39f49d4524f73ac6875a037f031a483a9fb65db23c6bc63`.

`package.log` yerel paketleri, `package-pilot.log` yeni bir projede arşivden derlenen Rust istemcisini belgeler. `pilot.csv` ve `rust-pilot.csv` dört sonuçta eşleşti. Vektör bir kez kaydedildi, veritabanı kapatılıp yeniden açıldı, X ve Y sorguları eklendi. NumPy referansı ile 10⁻¹² mutlak hata sınırında X+ 0,5 ve Y+ 1 bulundu. Eşik 0,4 iken ikisi de seçildi. 0,7 olduğunda yalnız Y seçildi. İkinci sorgu çiftinde ek blok okunmadı. Python pilotunda eklenen sayım gözlemi yeniden açılışta da doğrulandı. Dış araştırmacı geri bildirimi alınmadı.

## Başarısız girişimler ve sonraki adımlar

İlk temiz kurulum çalışmasında maturin başlatıcısı bulunamadı (`ci-first-attempt.log`). CLI yolu düzeltildi. Bir önceki pytest geçici dizin temizliğinde Windows erişim uyarısı görüldü. Son kontrol ayrı bir dizin kullandı. Geliştirme sırasında fixture üreticisindeki satır sonu, eşzamanlılık testindeki Rust ödünç alma hatası ve açık WAL dosyasını ikinci tanıtıcıyla okumaya çalışan Windows testi düzeltildi. Doğrudan `cargo package` boş HEAD yüzünden başarısız oldu (`rust-package.log`). Kaynak izin listesini kullanan geçici dizin yöntemi geçti. Lisans ve depo metaverisi uyarısı sürüyor. Otomatik lisans seçilmedi. Son yerel testlerde başarısız test yok.

1. Üretim öncesinde CI matrisini, ayrılmış güç kaybı düzeneğini ve Windows yayın dayanıklılığını doğrulayın. Yerinde otomatik eski segment silme uygulanmadı. Kopya yayımlama ve geçici dizin bırakma testleri bu riski tamamen kapatmaz.
2. Tarihsel ve güncel paketlerin aynı yükte sıraları dönüşümlü ölçülsün. Kısmi indeks ve sıcak sorgu dahil mutlak gecikme değişkenliğinin kaynağı ayrıştırılmadan bir sürüm hızlanması iddiasında bulunmayın.
3. Harici Hermit akışının Python desteğini, kalıcı operatör saklama gereksinimini ve çok eksenli işlemlerin çalışma belleğini ayrıca değerlendirin. Kaynak korunarak dizin değiştirme ve başarısız aktarımlardan kalan sahipsiz blokların maliyetini izleyin.
4. Bir araştırmacının kendi sağladığı durum ve beklenen sonuçlarla tekrarlayabileceği harici pilot planlayın. Testlerde gerçek kullanıcı verisi ve devre yürütme kullanılmadı.
