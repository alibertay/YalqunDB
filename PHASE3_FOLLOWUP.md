# YalqunDB · Phase 3 ek doğrulama

Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen. Bu belge [ilk rapordan](PHASE3_REPORT.md) sonraki değişiklikleri kapsar. [Tekrar komutları](benchmarks/README.md) ve [araştırma pilotu](RESEARCH_PILOT.md) ayrı dosyalarda. Ham kanıtlar `benchmarks/raw/followup/` altındadır ve Git dışında kalır.

**Karar** — Windows ve Linux'ta temel matematik, paket ve kurtarma kontrolleri geçti. Yerel deneysel kullanıma devam edilebilir. Fiziksel güç kaybı, gerçek macOS yürütmesi ve bağımsız araştırmacı değerlendirmesi açık. Performans deneyleri genel bir sürüm hızlanması göstermedi.

## Kontrol listesi

| İş | Sonuç ve kapsam | Değişen dosyalar, komut ve kanıt |
|---|---|---|
| YQ3-01, 02 | Windows 11 x64 ve Ubuntu 26.04 WSL2 x64, ext4. Her birinde 76 Rust testi geçti. fmt, clippy ve release derlemesi başarılı. | `python scripts/check.py`, `windows.log`, `linux/check.log`, `linux/environment.txt`. Başlangıçtaki Linux çalıştırmasında 73 Rust testi geçti. |
| YQ3-02, 10 | Her iki temiz wheel kurulumunda 25 test geçti. Cirq ve Qiskit içe aktarımı bekleyen iki test atlandı. Ayrı ortamlarda platform başına 27 test geçti. | `python -m pytest -ra`, `pytest.xml`, `full-python.xml` ve `linux/` altındaki eşleri. Qiskit 2.6.3, cirq-core 1.8.0, PennyLane 0.45.1, NumPy 2.5.5. Temiz ortamda NumPy 2.2.6 kullanıldı. |
| YQ3-02 | Apple Silicon için Rust çalışma alanı ve Python bağlayıcısı hedef tür kontrolünden geçti. | `PYO3_CROSS_PYTHON_VERSION=3.13 cargo check --locked --workspace --all-features --all-targets --target aarch64-apple-darwin`. `linux/apple-check.log` ve `linux/apple-recheck.log`. Bağlama, wheel ve macOS çalışma testi yapılmadı. GitHub matrisi uzakta tetiklenmedi. |
| YQ3-03, 04 | Windows'ta yazmayı diske iletme isteği, Linux'ta var olan hedefin üzerine yazmayı önleyen atomik adlandırma ve hata dönüşünde geçici snapshot temizliği eklendi. Her iki sistemde aynı 20 hata senaryosu geçti. | `src/format.rs`, `src/compaction.rs`, `src/storage.rs`, `Cargo.toml`, `Cargo.lock`. `cargo test --lib process_matrix --locked -- --nocapture`, `faults.log` ve `linux/faults.log`. [Kurtarma](RECOVERY.md). |
| YQ3-05, 07 | İki RID önbellek testi, sabit okuyucu, hata veren lider ve rollback kontrolleri her iki platformda geçti. | `tests/test_cache_matrix.py`, `tests/compact.rs` ve `src/flights.rs`. Yukarıdaki tam test günlükleri. |
| YQ3-06, 08 | X, Y ve özel bazda çok eksenli tek sonuç, Pauli varyansı ve yoğun Hermit momentleri tam vektör yüklemeden hesaplandı. Python harici alt üçgen ve bitişik matris bellek görünümünü destekliyor. | `src/block_math.rs`, `src/stream.rs`, `src/operations.rs`, `python/src/lib.rs`, `tests/block_math.rs`, `tests/test_block_math.py`. `cargo test --test block_math --test stream` ve `python benchmarks/large_math.py`. `targeted.log`, `large-math.json`. |
| YQ3-09 | Dört yük ve iki politikada toplam 32 deney. Sabit varsayılan korundu. | `python benchmarks/adaptive_extended.py`, `adaptive-extended.json`. |
| YQ3-10 | Önceki ve güncel paket dönüşümlü çalıştırıldı. İki yönlü dosya aktarımı, ölçüm ve tekrar açma doğrulandı. Dış kullanıcı katılmadı. | `benchmarks/paired.py`, `benchmarks/handoff.py`, `benchmarks/research_pilot.py`, `tests/test_research_pilot.py`. `paired.json`, `handoff.json`, `pilot.csv`, `rust-pilot.csv`, `linux/pilot.csv`. |

Windows proje ortamındaki eski bağlayıcı `maturin develop --release --locked --offline -m python/Cargo.toml` ile yenilendi. `editable.xml` kaydında 25 test geçti, iki isteğe bağlı test atlandı. Sonuçlar aynı testlerin farklı ortamlarda tekrarıdır. Platformlar ve kurulumlar arasında test sayıları toplanmaz. Windows Python 3.13.1, Linux Python 3.13.18, Rust 1.85.0 ve maturin 1.16.0 kullanıldı. Linux bağımsız bir fiziksel makine üzerinde sınanmadı. Windows ve Linux altında kullanılan çekirdek, SDK, test ve Cargo dosyaları `linux/sources.sha256` ile karşılaştırıldı. Rustix 0.38.44 zaten kilitliydi. Linux'ta doğrudan bağımlılık haline geldi. Windows için windows-sys FileSystem özelliği açıldı. WAL, manifest ve segment biçiminde değişiklik yok.

## 1 GiB dahil büyük vektörler

`examples/scale.rs` ile seed 20261222, bağımsız gerçek ve sanal bileşenler, iki geçişte norm düzeltme. Alt ve üst kübit birlikte Y bazında değerlendirildi. Dört sonuç ayrı süreçlerde üretildi. Toplamı 1 ve uygun iki sonucun toplamı tek kübit marjinali ile eşleşti. Pauli X varyansı için ortalama karesi ile varyans toplamı 1 çıktı. Sayısal hata sınırı 10⁻¹¹. Zamanlar her boyut ve işlem için tek bir release örneğidir.

| Boyut | Y iki kübit sonuç 0 ms | Blok | Süreç tepe RSS B | Pauli X varyans ms | Blok | Süreç tepe RSS B |
|---|---:|---:|---:|---:|---:|---:|
| 16 MiB | 14,425 | 256 | 5.505.024 | 23,966 | 1.024 | 5.509.120 |
| 256 MiB | 134,121 | 4.096 | 5.505.024 | 425,631 | 16.384 | 5.525.504 |
| 1 GiB | 541,370 | 16.384 | 5.513.216 | 1.694,587 | 65.536 | 5.509.120 |

Blok boyutu 4.096 genlik ve 4 bayt CRC. Tampon bütçesi 131.080 B. Ölçülen en büyük tek tahsis 65.540 B. Projeksiyon her bloğu bir kez okur. Varyans önce ortalamayı, ardından kalanın norm karesini toplar. Tek Pauli terimi için iki geçişte toplam dört vektör okuması gerekir. İşletim sistemi önbelleği boşaltılmadı. Bu sayaçlar dosya arayüzündeki mantıksal taleplerdir. Fiziksel disk trafiği tek sorguya ayrılamaz. Yoğun Hermit çarpımında bellek sınırı korunur ancak veri okumaları blok çifti sayısıyla artar. Çağıranın operatör belleği tampon bütçesine dahil olmaz.

Rust'ta dört kübitin 16 alt kümesi, beş blok genişliği, ters sıralı eksenler, karmaşık özel baz ve bütün sonuçlar yoğun referansla karşılaştırıldı. Python'da dosyaya eşlenmiş koordinatlar, bitişik ve Fortran sıralı matrisler, karmaşık katsayılar, varyans ve üç kübitlik Y marjinali NumPy ile doğrulandı. Kalıcı operatör dosyalarının sahipliği çağırandadır. Salt okunan harici NumPy verileri WAL'a kopyalanmaz veya geçmiş sürümle ilişkilendirilmez.

## Adaptive politika

256 kayıt × 1.024 complex128 genlik, 4 MiB canlı veri. Dört tekrar, her tekrarda 16 tur ve dönüşümlü politika sırası. Seed 20261222. Zamanlar 64 okumanın birleşik medyanı. Her iki politika için aynı durum dizileri, aynı işlem sınırları, aynı WAL baytı ve aynı blok talepleri doğrulandı. Her satır NumPy ile karşılaştırıldı.

| Her turda değişen RID | Bütçe | Okuma fixed / cost µs | Yazma dahil fixed / cost µs | Tur grubu başına isabet fixed / cost | Blok |
|---|---:|---:|---:|---:|---:|
| 0 | 512 KiB | 354,1 / 302,4 | 354,3 / 302,6 | 3584 / 3584 | 1024 |
| 32 dönüşümlü | 512 KiB | 946,45 / 850,1 | 12935,5 / 12495,6 | 2688 / 2528 | 2944 |
| 256 | 512 KiB | 4006,4 / 3937,75 | 93410,75 / 94717,2 | 0 / 0 | 16384 |
| 0 | 8 KiB | 394,25 / 443,85 | 394,55 / 444,0 | 0 / 0 | 1024 |

Sabit veride geniş bütçeyle 354,1 / 302,4 = 1,17×. 8 KiB'de 394,25 / 443,85 = 0,89×. Değişken yükte maliyet politikası bazı değerleri daha geç sakladı. Blok tasarrufu görülmedi. Bütçe, erişim dağılımı ve yazma oranından bağımsız bir üstünlük kanıtlanmadı.

## Yerel paketlerin dönüşümlü karşılaştırması

Önceki paket ilk Phase 3 raporundaki Windows wheel'idir. Dört çiftin sırası eski-yeni, yeni-eski, eski-yeni ve yeni-eski. Her paket ayrı Python sürecinde aynı makinede çalıştı. Her hücre dört p50 değerinin medyanıdır. Pay önceki paket, payda güncel pakettir.

| İş | Önceki | Güncel | Önceki / güncel |
|---|---:|---:|---:|
| 256 satır sıcak sorgu | 64,40 µs | 65,45 µs | 0,984× |
| 512 satır kısmi indeks | 26,20 µs | 26,65 µs | 0,983× |
| Üç okuyucu ve bir commit | 640,95 µs | 665,75 µs | 0,963× |
| 64 MiB canlı veriyi kompakt kopyalama | 231,935 ms | 234,525 ms | 0,989× |

Güncel sürüm bu dört medyanda %1,1–3,9 daha uzun sürdü. Dört çift nedensellik veya istatistiksel anlamlılık için yeterli kanıt sağlamaz. Son çiftte iki kopyalama süresi de 512 ms'yi aştı. Her grupta 4.592 WAL baytı ve okuyucular için 19.200 blok doğrulandı. Sıcak sorgu her çalıştırmada sıfır ek blok istedi. Kompakt kopyada iki sürümde de 76.635.948 B'den 67.183.786 B'ye geçildi. 9.452.162 / 76.635.948 = %12,33 yer tasarrufu. Üç kompakt kopyanın toplam CPU süresinin koşular arası medyanı önceki pakette 578,125 ms, güncel pakette 554,688 ms. Kaynak otomatik silinmedi.

## Pilot, hatalar ve açık işler

- Her iki yönde kapalı snapshot diğer sisteme taşındı. Tohumlu 32 çekim, Bell fazı, koşullu 20 değeri, ölçüm, ek sayım ve compact sonrası iki açılış doğrulandı. Windows ve Linux wheel pilotları ve paketlenmiş Rust istemcisi dört eşik/baz sonucunda eşleşti.
- İlk test geliştirmesinde iki giriş bloğunun CRC'leri için 4 B eksik bütçe ayrıldı. İlk Rust kontrolü ve her iki sistemdeki Python testi Budget verdi. Tek çalışma tamponu ve bir CRC için 132 B, iki giriş bloğu için 136 B gerektiği ayrı testlerle doğrulandı. `linux/check.first.log`, `full-python.first.log`. Son yerel çalıştırmalarda başarısız test kalmadı.
- Gerçek güç kaybı denenmedi. [Laboratuvar prosedürü](RECOVERY.md) için izinli donanım ve ayrı gözlemci gerekiyor. Windows'taki yazma isteği güç kaybına ilişkin ölçülmüş güvence sağlamaz. Diğer Unix sistemlerinde eşzamanlı hedef dizin oluşturma yarışı ayrıca sınanmalı. Otomatik eski segment silme yapılmıyor.
- macOS çalıştırıcısı ve dış araştırmacı katılımı yok. [Girdi ve değerlendirme formu](RESEARCH_PILOT.md) hazırlandı. Yalnız sentetik girdiler kullanıldı. Uzak repoya gönderim, otomatik commit ve paket yayını yapılmadı.

## İzlenebilirlik

Ölçüm kaynak özeti `cdab943304e339c9948e84c773f7f127fdfffb27b6d01b908791bab27cc8f7d6`. Son özet `4f368967828a85d22269b253dbd07e4eb2a3fb75d0faafb7ffdd7bc2bc46825b`. Fark, platformlar arası kontrol için eklenen `benchmarks/handoff.py`. Kilit dosyası `bf68a4b132f69efee3b8a39df59b3e389e1287a5198eab3e8d394084452301bf`. Windows CPU, RAM, Git durumu ve komut sürümleri `final.json` içindedir. Paket dosyaları aynı 0.1.0 sürüm numarasını taşıdığı için karşılaştırmada SHA-256 kullanıldı.

| Yerel paket | Boyut B | SHA-256 |
|---|---:|---|
| `target/package/yalqun-0.1.0.crate` | 98384 | `1eeeeedc1e891244cdf3ec56ccef4021f3f6975b86383e8b12658fecc4666e9e` |
| `target/wheels/yalqun-0.1.0-cp313-cp313-manylinux_2_35_x86_64.whl` | 1113792 | `bd8b4a6adf57f3e05da95480705682118e187fba25749f2a6612edb2d05e32ae` |
| `target/wheels/yalqun-0.1.0-cp313-cp313-win_amd64.whl` | 922333 | `ecc6d725aacdffc54f870b5c718a288157a20eacb1ae12414431d2cc5de73fab` |
