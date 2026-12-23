# YalqunDB • Phase 2 uygulama raporu

22 Aralık 2026 · Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.

[Kontrol listesi](IMPLEMENTATION_PROGRESS.md) 29 kalemin her biri için sınanan kapsamı gösterir. Son çalışmada dört açık kalem için kod ve testler eklendi. Ayrıca bağımsız okuyucular, gözlem belleği sınırı ve erişilemeyen blokları ayıklayan dizin kopyası uygulandı. [İlk rapor](docs/phase2-first-report.md) önceki durumu korur. Motor kullanıcıların sunduğu kuantum verilerini tek tablolu, gömülü bir veritabanında işler. Devre yürütmez.

## Başlangıç ve doğrulama

Depoda Git commit geçmişi yoktu. Kaynaklar, eski görevler, ölçümler ve yerel ilk wheel incelendi. Değişiklik öncesinde fmt, katı Clippy, 30 Rust ve 9 Python testi geçti. Bu son çalışmanın başlangıcında 47 Rust ve 16 Python testi geçti. Önceden var olan test hatası saptanmadı.

| İki uniform kayıt | Arşiv sürümü | Devralınan sürüm | Son sürüm |
|---|---:|---:|---:|
| Stored p00 blok okuması | 0 | 0 | 0 |
| Dinamik p10 ilk çağrı | 2 | 2 | 2 |
| p10 ikinci çağrı | 2 | 0 | 0 |
| Hesaplanmış stored p10 ekleme | SchemaChange | 0,25 | 0,25 |
| Yeni zorunlu skaler sütun | SchemaChange | SchemaChange | Varsayılan veya RID başına değerle çalışır |

Eşik değişikliği p10 sonucunu korudu. Tek durum değişiminden sonra ilgili sorgu bir blok okudu. Önbellek kapalı karşılaştırmada her p10 çağrısı iki blok istedi. Başlangıçtaki önbellek düzeltmesi ve hesaplanmış alan geçişi korundu.

## Testle doğrulanan kapsam

- **001–007**. Açık ve örneklenmiş işlem bağlamları, koşullu alanlar, görünürlük, farklar ve çakışma ilkeleri korunuyor. Katalog başına ortak tipli grafik yeni filtre, alan, dal ve izdüşümlerde aynı alt ifadeyi paylaşabiliyor. Bir satırda seçilmeyen dal çalışmıyor. Aynı matematik işlemleri sorgular arasında değişmez durum kimliğiyle yeniden kullanılabiliyor. [Grafik](tests/graph.rs) ve [önbellek](tests/cache.rs).
- **008–014**. Z marjinalleri ilgili blokları akışta işler. X, Y, özel tek-qubit bazlar, yapılandırılmış gözlenebilirler, yoğunluk matrisi ve entropi ayrımları sınandı. Birlikte örnekleme aynı etiketi koruyor. Ölçüm ve geçmiş atomik olarak geri yükleniyor. Önceki sonucun metadata anahtarı bağlamsal farkla çakışıyordu. Tekrar ölçüm ve değiştirme testleri düzeltmeyi doğruladı. [Kesinti](tests/crash.rs), [kuantum](tests/quantum.rs) ve [geçmiş](tests/history.rs).
- **015–016, 018–020**. Dört şema geçişi, üç işlev politikası, skaler varsayılanlar ve RID başına değer desteği mevcut. Bağımsız Rust geçiş işçisi isteğe bağlı. Karışık bağlaçlar, bütçeli ROBDD ve katalogda tanımlı kısmi indeksler tarama sonuçlarıyla karşılaştırıldı. Gözlem sütunları sayım, seyrek, tek hassasiyet, yoğunluk, stabilizer, MPS ve sınırlı bağlantılı tensör ağlarını destekliyor. MPS kesme bilgisi, desteklenen işlemler ve kullanıcı tarafından sonuç başına bildirilen Z olasılığı hata tahminleri Python'da yazılıp Rust'ta denetlendi. Bu tahminler küresel bir sınır sağlamaz. [Şema](tests/extension.rs), [gösterimler](tests/payload.rs).
- **021–023**. COW blokları ve CRC korundu. 132 baytlık blok bütçesinde 128 bloklu vektörün bir Z marjinali tek blokla cevaplandı. Python tarafında özel baz, kısmi iz, iç çarpım, kovaryans, gözlem sütunları, örneklenmiş işlem ve kısıtlı kaynak çevirisi eklendi. [Sayaçlar](tests/diagnostics.rs), [Python](tests/test_continuation.py).
- **027–029**. Bir ölçüm WAL çerçevesinin her eksik öneki eski duruma döndü. Tam çerçeve çekilişi ve yeni durumu birlikte geri yükledi. Hatalı giriş, yarıda kalan geçiş, CRC hataları, eşzamanlı oturum, geri alma ve RID referansları sınandı. Rehberler ve ölçüm çıktıları güncellendi.

## Son çalışmada tamamlanan kapsam

| Kalem | Doğrulama |
|---|---|
| 017 | [Çıkarım](tests/chains.rs) aynı bağlaç zincirindeki önceki karşılaştırmaları kullanıyor. Ayrı Z sonuçlarının sınırları birleştiriliyor. Aynı sonuç bir kez hesaba giriyor. Yaklaşık gözlemlerde sayısal pay ve bildirilen tahminler yetmezse normal hesaplama yapılıyor. Sonuçlar referans kipinde karşılaştırıldı. |
| 024 | [Python geçişleri](tests/test_remaining.py) zorunlu skaler sütunları RID başına doldurabiliyor. İşçi sınırlı gruplarda geçiş yapabiliyor. Rust aynı dizinden katalog ve değerleri okudu. Probability, Type, Null ve geçiş hataları kontrol edildi. [Ortak dosya testi](tests/test_interop.py) sıkıştırmadan sonra ölçüm sonucunu, önceki durumu ve ekleri de doğruladı. |
| 025 | [Profil](tests/telemetry.rs) motorun segment isteklerini, isteğe bağlı iş parçacığı tahsislerini ve aygıt trafiğini ayırıyor. Rust uygulaması izleyici kullanmadığında tahsis bilgisi None. Python eklentisi izleyiciyle derleniyor. |
| 026 | [Altı performans sürücüsü](BENCHMARKS.md) çalıştırıldı. Eklenen 64 MiB deneyinde blok erişimi, Z marjinali, eşzamanlı okuma ve yazma ile sıkıştırma sonrası sonuçlar doğrulandı. |

### Depolama ve eşzamanlılık

[Depolama testleri](tests/compact.rs) açık işlemi, yetersiz bütçeyi, bozuk blokları, eksik sıkıştırma görüntüsünü, silinen RID'ye referansı, dal ve sürüm kimliklerini, bekleyen şema geçişini ve eşzamanlı okumaları kapsıyor. `reader()` oluşturulurken satır metadatası ve indeksler kopyalanıyor. Değişmez veriler ile derlenmiş planlar paylaşılıyor. Sorgular ayrı dosya imleçleri ve ayrı önbelleklerle ilerliyor. Yazmalar tek motorda sıralı kalıyor.

`compact_into` erişilebilir blokları yeni bir dizine yazıyor. Paylaşılan fiziksel blok bir kez taşınıyor. Dizin yeniden açılıp denetlendikten sonra yayımlanıyor. Kaynakta otomatik yer açma veya otomatik geçiş yapılmıyor. Yeni kopya için ek disk alanı gerekiyor.

## Uyumluluk, kapsam ve riskler

- Paket ve crate adı `yalqun`. İlk wheel ile yazılan bir dizinde önceki kontrolde RID 1 ve p00=0,25 okundu. Eski okuyucular yeni Payload, Reported, Observed, Origin, Relocate ve Seal biçimlerini tanımaz. Eski motorla açmanız gerekebilecek bir kaynağı güncellemeden önce ayrı kopyasını saklayın.
- `ir::Op::Logic` terim başına kanıt taşıyor. `Stats` ve `Profile` genişledi. Bu tiplerle doğrudan çalışan Rust koduna uyarlama gerekebilir. Bağlamsal fark varken belirsiz kapsamla UPDATE veya DELETE Context hatası verir.
- `retain(id,n)` sınırının düşürülmesi satırın fazla sürümlerini hemen görünmez yapıyor. Önceden açılmış okuyucular ve ayrı dallar korunuyor. Saklama değişikliği işlem içinde geri alınabiliyor.
- Gözlemler RAM'de tutuluyor. Yeni varsayılan kabul bütçesi 256 MiB. Daha büyük veri kümeleri için açılışta sınırı değiştirin. Bu bütçe süreç belleği garantisi vermez. Tek atomik WAL çerçevesi 16 MiB. Çok büyük zorunlu alan geçişleri için varsayılanlı kademeli geçiş kullanılabilir.
- Sadece kanıtlanabilen eşik ve normalizasyon ilişkileri kullanılıyor. Özel baz desteği tek qubit ortonormal bazlarla sınırlı. Tensör ağında ikili bağlar ile site ve bağ sayısı toplamı en fazla 22. Ölçüm ve tarihçe yoğun durumlar için. Doğrudan SDK incelemesi temel veriyi kullanır. Görünürlük erişim yetkisi sağlamaz.
- Bağımsız okuyucuların sonuçları açıldıkları ana aittir. Çok yazıcılı iyimser yürütme ve sürece özel fiziksel disk sayımı yoktur. Linux sayaç yolu bu Windows ortamında denenmedi. Gerçek güç kaybı ve bütün hata kombinasyonları sınanmadı.

## Son doğrulama

| Kontrol | Sonuç |
|---|---|
| `cargo fmt --all -- --check` ve `rustfmt --edition 2021 --check src/operations.rs` | Geçti |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Geçti |
| `cargo test --workspace --all-features` | 58 geçti |
| `maturin build --release --locked -m python/Cargo.toml` | CPython 3.13 Windows x64 wheel üretildi |
| `python -m pytest -q` | Release eklentisi ve ayrı dizine açılmış wheel ile ayrı ayrı 20 geçti |
| `python examples/experiment.py` | RID 1, p00 0,25 ve sıfır ek blok okuması |
| Performans ve sonuç denetimleri | Altı sürücü geçti |

Çerçeve testleri `target/framework-parity` altında NumPy 2.5.5, Qiskit 2.6.3, Cirq Core 1.8.0 ve PennyLane 0.45.1 kullandı. Yalnız hazır veri aktarıldı. Kurulum sırasında ortamın httpcore/h11 ve numba/NumPy sürüm uyarıları görüldü. Bu ek paketler proje bağımlılıklarına alınmadı. Harici pytest eklentileri kapalıydı. Performans koşuları projenin NumPy 2.2.6 ortamında yapıldı.

[Son ölçümlerde](BENCHMARKS.md) 256 kayıtta Python p10 medyanı önbelleksiz 466,4 µs, sıcak 63,7 µs ve ifadeyi paylaşan ikinci sorguda 64,1 µs çıktı. Son iki yükte 200'er çağrı sıfır ek durum bloğu istedi. 512 kayıtta kısmi indeks ile tam tarama medyanları 25,7 ve 135,8 µs oldu. Adaptive bu küçük ifadede virtual alandan daha pahalı kaldı.

64 MiB veriyle üç okuma ve bir yazma grubunun medyanı paylaşılan bağlantıda 1,590 ms ve önceden açılan bağımsız okuyucularla 0,646 ms oldu. Yazıcı sorgu sonucunu etkilemeyen bir alanı değiştirdi. Fiziksel sayaçlar aygıttaki tüm süreçleri içeriyor. Bu veriler yalnızca ölçülen makine ve yükü tanımlar.

## Önerilen sonraki aşama

Öncelik gerçek güç kesintisi ve çoklu işletim sistemi doğrulaması. Büyük kataloglarda okuyucu oluşturmanın bellek maliyeti ve gözlemlerin WAL'dan yüklenmesi ayrıca ölçülmeli. Otomatik dosya değişimi düşünülürse açık okuyucu ömrü ve güvenli geri dönüş davranışı önceden sınanmalı.
