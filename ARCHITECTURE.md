# YalqunDB • Mimari

Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.

YalqunDB koşullu, fonksiyon tabanlı bir depolama motorudur. Kaynak durum veya gözlem dışarıdan gelir. Motor devre çalıştırmaz.

1. `src/parser.rs` kayıt dosyasını tek tablo, alanlar, isimli saf ifadeler ve sorgulara ayırır. Yeni tanım tüm kaynakla verilir.
2. `src/ir.rs` tipleri ve döngüleri denetler, fonksiyonları açar, katalog sürümü başına ortak bir tipli ifade grafiği üretir. `src/evaluation.rs` düğüm değerlerini tek satır ve tek argüman kümesi boyunca paylaşır. Kol seçimi ve kısa devre hangi bağımlılıkların hesaplanacağını belirler. Basit filtreler doğrudan VM yolunu kullanabilir.
3. `src/predicate.rs` bit testlerini maske veya ROBDD ile çalıştırır. İç içe bağlaçlarda sıralı düğümleri ve alt işlemleri paylaşır. Bütçe yetmezse tipli ifadeye döner. Uyumlu eşiklerin ve ayrı Z sonuçlarının sınırlarını bir bağlaç zinciri boyunca birleştirir. Kanıt yetersizse ifadeyi değerlendirir.
4. `src/db.rs` RID dizini, katalog, işlem, sıralı indeksler, bağlamsal farklar ve geçişleri yönetir. Sadece kayıtlı sorgular `execute` ile çağrılır. SDK ayrıca açık matematik ve yönetim metotları sunar.
5. `src/context.rs` bit sırasını, görünürlük ve çakışma kurallarını uygular. `src/vm.rs` aynı tipli komutları sıralı veya özyinelemeli değerlendirir. Referans yolunun IR'ı ortak olduğu için bağımsız NumPy testleri de kullanılır.
6. `src/storage.rs` sağlama toplamlı özel segmenti ve WAL'ı yönetir. `src/operations.rs` kayıtlı işlemleri örnekleme, ölçüm ve sürüm erişimiyle birleştirir. `src/quantum.rs` ve `src/representation.rs` matematik ve kaynak türlerini tanımlar.
7. `python/src/lib.rs` PyO3 köprüsüdür. `python/py/yalqun` NumPy girişlerini, kilidi ve Python kaynak dönüştürücüsünü içerir.

## Güncelleme ve geçişler

Yeni katalog sürümü tek WAL grubunda etkinleşir. Eklenen alan için hesaplama, tipli varsayılan değer veya her canlı RID için açık skaler değer gerekir. Tablo değişikliği, alan silme, tip ve temel depolama sınıfı değişimleri reddedilir. Yeni şemada eski sorgu sürümüyle okuma güncel satırları görür. Alan tanımları değişmişse eski sürümle yazma reddedilir.

- Lazy varsayılandır. Uygun ilk erişimde bekleyen alanlar topluca doldurulur. Tek bir RID ile sınırlı değildir.
- Immediate kayıt sırasında tamamlanır. Büyük geçişlerde WAL çerçeve sınırına dikkat edin.
- Background sorgu başında 8 satırlık gruplar işler. Yazmadan önce bekleyenler tamamlanır. Rust'ta `SharedDatabase::migrate_background(batch)` ve Python'da `db.migrate_background(batch)` bağımsız işçi başlatır. İşçi her grup sonunda kilidi bırakır.
- Manual için `migrate_batch` çağrılır. Eksik hesaplanmış alanlar okumada geçici üretilebilir. Tamamlanmadan ilgili indeksle aday daraltılmaz.
- Preserve var olan stored değerleri korur. Bağımlılık değişiminde güncel ifade geçerlidir. Recompute geçişte tüm kalıcı hesapları, OnWrite sonraki yazmada satırın kalıcı hesaplarını yeniler.

İlerleme kalıcı satır farkları ve şema işaretlerinden yeniden kurulur. Birden çok veritabanı, sunucu, dağıtık kilitler ve native derleme bu sürümde yoktur.

## Okuma ve bakım

Derlenen katalog sürümleri `Arc` ile paylaşılır. Her `reader()` satır metadatasını, sıralı indeksleri ve gözlem tanıtıcılarını kopyalar. Okuyucu açma maliyeti satır sayısıyla büyür. Yeni bir segment imleci bağımsız okumaya izin verir. `src/compaction.rs` yeni bir dizine erişilebilen blokları taşır ve `src/storage.rs` mantıksal sürüm kimliklerini fiziksel konumlara çevirir. `src/telemetry.rs` iş parçacığı tahsislerini ve sistem genelindeki aygıt sayaçlarını ölçer.

Rust'ta `ir::Op::Logic` artık terim başına isteğe bağlı çıkarım taşıyan bir vektör içerir. `Profile` ve `Stats` alanları genişledi. Bu tipleri doğrudan kuran veya ayrıştıran kodu güncelleyin.

## Phase 3 doğrulama yolları

[Kalıcı biçim](FORMAT.md) şema, dil ve dosya sürümlerini ayırır. [Kurtarma](RECOVERY.md) commit onayı ve kopya yayınını açıklar. `src/stream.rs` tek kübit genlik çiftlerini ve Pauli terimlerini bloklar üzerinden toplar. `src/flights.rs` aynı anda gelen hesaplamaları sınırlı bir tabloda paylaşır. `src/adaptive.rs` görünür bağımlılık değişimini ve saklama kararını izler. [Ölçüm kapsamı](PHASE3_REPORT.md) ve [deneylerin çalıştırılması](benchmarks/README.md).
