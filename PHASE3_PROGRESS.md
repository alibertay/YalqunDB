# YalqunDB · Phase 3

> Bu ilk çalışmanın ardından [ek doğrulama ve yeni paketler](PHASE3_FOLLOWUP.md) tamamlandı. Aşağıdaki sayılar önceki çalışmaya aittir.

Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.

[Son rapor](PHASE3_REPORT.md) · [Tekrarlama komutları](benchmarks/README.md) · [Dosya biçimi](FORMAT.md) · [Kurtarma](RECOVERY.md)

**Son yerel doğrulama** — 73 Rust testi ve çerçeve bağımlılıklarıyla 24 Python testi geçti. Temiz wheel ortamında 22 geçti ve iki isteğe bağlı test atlandı. Üç platformlu uzak CI, donanım güç kaybı ve dış kullanıcı değerlendirmesi bekliyor. YQ3-03, 07, 08 ve 09 için ayrı çalıştırmaların son toplu test kaydı `benchmarks/raw/check.log` içinde. Tüm ölçüm komutlarının çıkış kodları `benchmarks/raw/commands.json` içinde, ek tekrar komutları deney rehberinde.

Başlangıçta yerel Git deposu mevcut, commit sayısı 0. Kaynak özeti ve ortam bilgisi benchmarks/raw/baseline.json içinde. Ham ölçümler yerel tutulur. Hiçbir paket yayımlanmaz.

| İş | Durum | Değişen dosya, komut ve kanıt |
|---|---|---|
| YQ3-01 | Yerel doğrulama geçti | `.gitignore`, `benchmarks/environment.py`. `python benchmarks/environment.py baseline`, `cargo test --workspace --all-features --locked` ve `python -m pytest -ra -v`. `benchmarks/raw/phase2-{rust,python}.log` ve `baseline*.json`. |
| YQ3-02 | Windows yerel geçti, CI matrisi bekliyor | `.github/workflows/check.yml`, `scripts/check.py`, ortak `tests/fixtures`. `python scripts/check.py` → `benchmarks/raw/check.log`. Temiz wheel ortamındaki iki atlama `benchmarks/raw/pytest.xml` içinde. İsteğe bağlı çerçeveleri içeren tekrar `benchmarks/raw/full-python.xml` içinde. |
| YQ3-03 | Biçim kontrolleri geçti | `src/format.rs`, `src/storage.rs`, `FORMAT.md`. `cargo test --test format --test fixture --test compact --test crash`. Eski ve yeni bayt dizileri `tests/fixtures` altında. |
| YQ3-04 | 20 senaryo ve eski biçimden kesintili geçiş geçti, gerçek güç testi bekliyor | `src/recovery_tests.rs`, `src/compaction.rs` ve `RECOVERY.md`. `cargo test --lib --test format --test fixture --test stream --locked -- --nocapture` → `benchmarks/raw/faults.log`. Yerinde eski segment temizleme yok. |
| YQ3-05 | Eşitlik ve sayaçlar geçti | `python tests/test_cache_matrix.py` → `benchmarks/raw/cache.json`. Referans önbelleksiz ve taramalı. Test edilen görünümde iki RID var. |
| YQ3-06 | 20/24/26 ve Hermit akışı geçti | `src/stream.rs`, `src/operations.rs`, `examples/scale.rs`, `tests/stream.rs`. `cargo test --test stream --test diagnostics --test quantum` ve `python benchmarks/scale.py` → `benchmarks/raw/scale.json`. Tek eksen X/Y, Pauli ve akıtılan alt üçgen operatörü için en fazla iki durum bloğu gerekir. |
| YQ3-07 | 16 yük ve hata testleri geçti | `src/flights.rs`, `src/telemetry.rs`, `examples/readers.rs`. `cargo test --lib handoff`, `cargo test --test compact` ve `python benchmarks/readers.py` → `benchmarks/raw/readers.json`. |
| YQ3-08 | Rust ve NumPy geçti | `src/ir.rs`, `src/evaluation.rs`, `tests/optimized.rs`, `tests/test_optimization.py`. `cargo test --test optimized --test chains --test planner --test quantum --test history` ve `python -m pytest tests/test_optimization.py`. 132 durum ve iki sürüm. |
| YQ3-09 | Yerel karşılaştırma geçti | `src/adaptive.rs`, `src/db.rs`, `python/src/lib.rs` ve `tests/adaptive.rs`. `cargo test --test adaptive` ve `python benchmarks/adaptive.py` → `benchmarks/raw/adaptive.json`. Varsayılan sabit politika korundu. |
| YQ3-10 | Yerel paketler ve dahili pilot geçti | `Cargo.toml`, `scripts/package.py`, `benchmarks/pilot.py`, `benchmarks/pilot.rs`, `benchmarks/package_pilot.py`. `python scripts/package.py`, `python scripts/check.py`, `python benchmarks/package_pilot.py` → `benchmarks/raw/{package.log,check.log,package-pilot.log,pilot.csv,rust-pilot.csv}`. Araştırmacı geri bildirimi alınmadı. |

## Phase 2 kabul denetimi · değişiklik öncesi

Tam belirtilen davranışın testten geçtiğini, kısmi ilk isteğin daha geniş olduğunu belirtir. Tümüyle eksik veya kanıtsız bir başlık saptanmadı. Eksik genel merge ve maliyet modeli ile doğrulanamayan gerçek güç kaybı ayrıca kaydedildi. Test yolları yukarıdaki iki başlangıç günlüğüyle eşleşir. Sonraki düzeltmeler bu ilk durumun sınıflandırmasını değiştirmez.

| YQ2 | Kaynak | Kontrol | Sonuç | Kapsam |
|---|---|---|---|---|
| 001 | src/context.rs | tests/context.rs | Tam, geçti | Açık ve örneklenmiş bağlamlar, q[0] sağ bit, oturumlar ve işlem yalıtımı. |
| 002 | src/parser.rs | tests/transactions.rs | Kısmi, geçti | Kural kolları ve açık eşlemeler, bağımlılıklar ve ortak etiketler. Sonuçlar skaler, korumalar bit maskeli. |
| 003 | src/context.rs | tests/context.rs | Kısmi, geçti | Tablo, kayıt ve alan maskeleri, yoğun ve seyrek gözlemler, koşullu silmeler ve referanslar. Genel varlık ifadeleri sınırlı. |
| 004 | src/db.rs | tests/transactions.rs | Kısmi, geçti | Kapsamlı ekleme, güncelleme ve silme ile strict, first, last, priority ve saf sayısal max. Genel merge işlevi yok. |
| 005 | src/storage.rs | tests/cache.rs | Kısmi, geçti | Sabit durum kimliği ile sorgular arası paylaşım, tek durum yenileme ve rollback. Ayrı snapshot önbellekleri ilk ölçümde bağımsız. |
| 006 | src/evaluation.rs | tests/history.rs | Kısmi, geçti | Sıklık ve giriş boyutuyla sınırlı saklama ve sayaçlar. İlk sürümde otomatik maliyet hesabı yok. |
| 007 | src/ir.rs | tests/graph.rs | Tam, geçti | Tipli ifade grafiğinde koşullar, alanlar ve korumalar arasında paylaşım. Tembel değerlendirme ve kapasite sıfırken satır içi kullanım sınandı. |
| 008 | src/quantum.rs | tests/quantum.rs | Kısmi, geçti | Yoğun Z/X/Y, tek kübit özel ortonormal bazlar ve sıralı marjinaller. Karmaşık fazlar ve Qiskit ile karşılaştırma. |
| 009 | src/quantum.rs | tests/payload.rs | Kısmi, geçti | İndirgenmiş yoğunluk, karma durum sadakati, entropiler, norm, iç çarpım ve kovaryans Rust'ta mevcut. DSL ve Python kapsamı daha dar. |
| 010 | src/quantum.rs | tests/quantum.rs | Tam, geçti | Kimlik, Pauli çarpımları, ağırlıklı toplam ve Hermit matrisi. Ağırlıklı toplam SDK üzerinden kullanılır. |
| 011 | src/operations.rs | tests/history.rs | Tam, geçti | Bell örnekleri, ortak değerler, aynı skaler değerleri toplama ve beklenti. Eski all_values arayüzü i64 ile sınırlı. |
| 012 | src/operations.rs | tests/test_phase2.py | Tam, geçti | Tekli, çoklu, koşullu ve ortak çekimler, sabit seed ve kayıtlı WHEN SAMPLE. Ortak etiketler ile salt okumanın WAL yazmadığı sınandı. |
| 013 | src/operations.rs | tests/crash.rs | Kısmi, geçti | Tüm eksenler ve alt kümeler, normalizasyon, tekrar projeksiyon ve değiştirme. Bir ölçümün bütün kesik WAL önekleri denendi. Gerçek güç kaybı doğrulanmadı. |
| 014 | src/compaction.rs | tests/compact.rs | Tam, geçti | Tutulan durumlar, dallar, ortak bloklar, üst sürüm ve yeniden açma. Sahipsiz bloklar yeni kopyadan çıkarılır. Yerinde otomatik temizlik yok. |
| 015 | src/db.rs | tests/extension.rs | Kısmi, geçti | Tipli varsayılan, canlı kayıt başına skaler tamamlama, dört taşıma ve üç işlev politikası. Atomik büyük taşıma tek çerçeveye sığmalı. |
| 016 | src/predicate.rs | tests/graph.rs | Tam, geçti | İç içe AND/OR, maske, sıralı indirgenmiş BDD ve bütçe bitince ifadeye dönüş. Her strateji için 32 bağlam. |
| 017 | src/predicate.rs | tests/chains.rs | Kısmi, geçti | Dahil ve hariç eşikler ile farklı Z sonuçları için güvenli çıkarım. Bildirilen hata ve uyumsuz durumda referans değerlendirme. |
| 018 | src/ir.rs | tests/index.rs | Kısmi, geçti | Ortak aralık, sıkıştırılmış RID dizileri ve kısmi ifade indeksleri. Tam kök veya baştaki koşul eşleşir. Bağlam, iptal ve yeniden açma taramayla sınandı. |
| 019 | src/representation.rs | tests/payload.rs | Kısmi, geçti | Yoğun bloklar ve seyrek, dağılım, sayım, tek duyarlık, karma, stabilizer, çarpım, MPS ve ikili ağ gözlemleri. Tüm işlemler her temsilde desteklenmez. |
| 020 | src/representation.rs | tests/test_continuation.py | Kısmi, geçti | Complex64 ve complex128, kesin sayım, MPS kesme ve Z sonucu başına hata tahmini. Küresel hata sınırı çıkarılmıyor. |
| 021 | src/storage.rs | tests/diagnostics.rs | Kısmi, geçti | Doğrudan ve dolaylı bloklar, yazarken kopyalama, CRC, bellek sınırı, norm, Shannon ve Z. 128 bloktan birinin okunması doğrulandı. |
| 022 | src/db.rs | tests/embedded.rs | Tam, geçti | Tipli girdi, oturum, arka plan, profil, snapshot, koşullu dağılım, tarihçe, ölçüm ve geriye dönük tamamlama. |
| 023 | python/src/lib.rs | tests/test_continuation.py | Kısmi, geçti | NumPy ve üç çerçevenin hazır verileri, kısıtlı işlev kaynağı, gözlem sütunları, özel baz, yoğunluk, örnekleme ve işlem sarmalayıcıları. Rust kapsamının alt kümesi. |
| 024 | examples/parity.rs | tests/test_interop.py | Kısmi, geçti | Rust ve Python dönüşümü, sıkıştırılmış kopya, faz, seed, sonuç, tarihçe, rollback ve ortak hata sınıfları. Tüm hatalar için eşdeğerlik matrisi yok. |
| 025 | src/telemetry.rs | tests/telemetry.rs | Kısmi, geçti | Plan, tekrar, koşul, indeks, süre, segment baytı, isteğe bağlı iş parçacığı tahsis ve aygıt sayaçları. Fiziksel G/Ç tek sorguya mal edilemiyor. |
| 026 | bench/large.py | benchmarks/raw/baseline-large.json | Kısmi, geçti | 64 MiB yoğun durum, ortak okuyucular, kompakt kopya, kurtarma, SQLite ve NumPy dahil altı sürücü. Windows x64 ölçüldü. |
| 027 | src/storage.rs | tests/crash.rs | Kısmi, geçti | Bozuk çerçeve ve blok, kesintili taşıma, ölçüm önekleri, gözlem iptali, koşullu silme ve rastgele durumlar. Donanım güç kaybı denenmedi. |
| 028 | README.md | tests/test_python.py | Kısmi, geçti | Rehberler ve örnekler incelendi. Python örnekleri test edildi. Belgelerdeki bütün örnekler ayrı ayrı çalıştırılmadı. |
| 029 | FINAL_REPORT.md | benchmarks/raw/phase2-rust.log | Kısmi, geçti | Önceki [rapor](FINAL_REPORT.md), yerel testler, wheel ve SDK doğrulaması. Üç platformda ortak kabul kanıtı yok. |
