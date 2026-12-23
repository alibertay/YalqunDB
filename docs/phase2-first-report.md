# YalqunDB • Phase 2 uygulama raporu

22 Aralık 2026. İlk prototipin saklama biçimi ve iki SDK'sı genişletildi. Uygulama devre yürütmez. 29 iş kaleminin her biri incelendi. [Görev günlüğünde](../IMPLEMENTATION_PROGRESS.md) belirtilen kapsamda 17 kalem doğrulandı, 12 kalem kısmi kaldı. Tam üretim uygunluğu iddiası yoktur.

## Uygulanan davranışlar

- YQ2-001–006. Sağ bit q[0] olarak korunur. İşlem kapsamı, bağlı etiketler, kural ve açık eşleme, görünürlük, kalıcı koşullu alan dalları, farklar, silme işaretleri, beş çakışma ilkesi ve temel referans denetimleri çalışır. Merge için saf sayısal maksimum seçildi. Önbellek değişmez durum kimliklerini, adaptive alanlar bağımlılıkları izler.
- YQ2-008–014. Z/X/Y ve tek-qubit özel bazları, beklenen değer, varyans, yoğunluk matrisi işlemleri ve ilişkili Bell alanları doğrulandı. Örnekleme ve ölçüm ayrı API'lerdir. Ölçüm sonucuyla durum tek WAL grubunda yayımlanır. Geçmiş sürümler, dallanma ve değişmeyen blokların paylaşılması vardır.
- YQ2-021–022. Rust SDK, bütçeli vektör okuma, ayarlanabilir bloklar, tek genlik erişimi, akışlı norm ve Shannon hesabı, CRC ve sürüm paylaşımı test edildi.
- YQ2-028–029. [README](../README.md) tüm kılavuzlara bağlanır. Paket, eski veriler ve performans sürücüleri doğrulandı.

## Kısmi uygulamalar ve eksikler

| Görevler | Çalışan kapsam | Açık kalan iş |
|---|---|---|
| 007 | Program içi komut paylaşımı, kayıtlar arası saf matematik önbelleği | Tüm skaler ifadeleri kapsayan ortak derleyici grafiği |
| 015 | Eklenen hesaplanmış alanlar, yeni sorgu ve fonksiyonlar, dört geçiş ve üç işlev ilkesi | Bağımsız arka plan işçisi, yeni ham alanlar için genel backfill |
| 016–018 | Tek tür bağlaç zincirlerinde maske, sınırlı indirgenmiş karar zinciri, eşik ve normalizasyon çıkarımı, sıralı ve sıkıştırılmış RID indeksleri | Genel iç içe boolean ifadeler, paylaşılan ROBDD havuzu, yaklaşık temsillerde ispat, bağımsız kalıcı kısmi indeks tanımları |
| 019–020 | Ek gözlemler, counts, sparse, karışık durum, tek hassasiyet, MPS, ürün ağları ve Z stabilizer alt kümesi | Bütün temsiller için doğrudan sorgulanabilir ana sütunlar, genel stabilizer ve tensör ağları, otomatik hassasiyet ve hata planlama |
| 023–024 | PyO3, NumPy, hazır çerçeve verisi adaptörleri, sınırlı Python karşılaştırma çevirisi, Qiskit doğrulaması | Rust matematik ve yönetim API'lerinin tamamı Python'da yok. Cirq ve PennyLane gerçek kitaplıklarıyla uçtan uca test yapılmadı. |
| 025–027 | Plan, profil, Python/Rust benchmark'ları, rastgele NumPy, ani süreç çıkışı, bozuk blok ve WAL, işlem ve referans testleri | Fiziksel aygıt trafiği ve tahsis izleme, geniş ölçekli paralel test, her güç kesintisi noktasının sınanması |

## Uyumluluk ve riskler

Önceki wheel ile oluşturulan dizin yeni wheel ile açıldı. RID 1 ve p00=0,25 korundu. Paket ve crate adı yalqun olarak kaldı. Yeni WAL varyantlarını önceki motor okuyamaz. Rust'ın açık enum çeşitleri genişlediğinden tüm olasılıkları eşleyen istemciler yeni kollar gerektirebilir. Geçiş öncesinde kapalı dizin kopyası alın.

Tek motor kilidi işlem yalıtımını sıralayarak sağlar. Gerçek paralel sorgu, OCC ve arka planda blok toplama yoktur. Açılışta WAL baştan oynatılır. İptal edilen vektörler dosyada kalabilir. İşlem başındaki metadata kopyası ve kalıcı gözlemler bellek tüketir. Doğrudan SDK inceleme metotları temel veriyi kullanır. Koşullu görünürlük yetkilendirme sınırı olarak kullanılmamalıdır.

## Doğrulama

Başlangıçta 9 Rust ve 3 Python testi geçti. Önceden var olan test hatası saptanmadı. Başlangıç sürümünde iki RID için p10 okuma sayıları 2 ve 2 idi. Yeni stored alan eklenmesi SchemaChange hatası veriyordu. Son durumda ilk çağrı 2 blok, aynı ve ortak ifadeli sorgular 0 ek blok, tek durum değişiminden sonra ilgili sorgu 1 blok okudu. Yeni p10 alanı geçiş sırasında ve yeniden açılıştan sonra kullanılabildi.

| Komut | Sonuç |
|---|---|
| `cargo fmt --all -- --check` ve `rustfmt --edition 2021 --check src/operations.rs` | Geçti |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Geçti |
| `cargo test --workspace --all-features` | 30 geçti |
| `python -m pytest -q --basetemp=target/pytest-yq2` | 9 geçti, Qiskit 2.6.3 dahil |
| `maturin build --release --locked -m python/Cargo.toml` | CPython 3.13 Windows x64 paketi oluşturuldu ve ayrı dizinde sınandı |
| [Dört performans sürücüsü](../BENCHMARKS.md) | Tamamlandı |

Python testlerinde üçüncü taraf pytest eklentileri kapatıldı. Qiskit bağımlılıkları ayrı target/reference-sdk dizininde kuruldu. Kitaplık bulunmazsa pytest bu tek karşılaştırmayı atlar.

256 kayıtlı iş yükünde önbelleksiz p10 p50 454,5 µs, sıcak p10 62,7 µs, ortak ifade 64,4 µs oldu. Son iki iş yükünde toplam ek durum bloğu okuması sıfırdı. Aynı ölçümde adaptive alan virtual alandan daha maliyetliydi. Bu sonuçlar tek makine ve belirli veri dağılımlarıyla sınırlıdır.

## Sonraki mühendislik sırası

Önce kalıcı temsil türlerini ortak sorgu IR'ına bağlayın ve tam Rust/Python eşdeğerlik testlerini genişletin. Sonra arka plan geçişi, WAL küçültme ve erişilebilir blokları koruyan temizlik ekleyin. Genel boolean derleyicisi ve kısmi indeksler için tarama ile karşılaştırmalı doğruluğu koruyun. Paralelleştirme kararını bu adımlardan sonra alın.
