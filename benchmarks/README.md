# Phase 3 deneylerini tekrarlama

Yalqun Rozi’ye ithafen. Bütün komutları proje kökünden çalıştırın. Testler geçici veritabanları kullanır. `benchmarks/raw` yerel çalışma alanıdır ve Git kapsamı dışındadır. Aynı komut önceki ölçümü değiştirebilir. Saklamak istediğiniz sonuçları önce ayrı bir dizine kopyalayın. Karşılaştırma sürücüsü `bench/final_*.json` dosyalarına dokunmaz.

## İlk kontrol

Hazır Windows ortamında `.\.venv\Scripts\python.exe scripts/check.py` yeterlidir. Yeni kurulumda Git çalışma ağacı, Rust 1.85.0, rustfmt, clippy, CPython 3.13 ve maturin 1.16.0 kullanın. Windows için MSVC derleyicisi gerekir. Yeni bir ortam için PowerShell örneği aşağıdadır.

```powershell
py -3.13 -m venv .venv
$env:Path = "$(Resolve-Path .venv\Scripts);$env:Path"
python -m pip install maturin==1.16.0 -r python/ci-requirements.txt
cargo fetch --locked
python scripts/check.py
```

`check.py` biçimlendirme, clippy, kilitli çalışma alanı testleri, release derlemesi, geçici ve temiz bir ortamda wheel kurulumu, pytest raporu ve NumPy pilotunu yürütür. GitHub matrisi aynı komutu Linux, macOS ve Windows için tanımlar. Uzak iş çalıştırılmadı. İsteğe bağlı SDK testleri ayrı ortamda NumPy 2.5.5, cirq-core 1.8.0, PennyLane 0.45.1 ve Qiskit 2.6.3 ile çalıştırıldı. Sürüm ayrıntıları `raw/frameworks.json` içinde. Bu bağımlılıkları içermeyen normal kontrolde iki test atlanır. Ek doğrulama komutu `python -m pytest -ra --junitxml=benchmarks/raw/full-python.xml`. Hata noktalarını tek başına görmek için `cargo test --lib --test format --test fixture --test stream --locked -- --nocapture` kullanın. Beklenen ve yakalanan lider paniği günlükte görünebilir.

## Paketler ve dahili pilot

```powershell
python scripts/package.py
python benchmarks/package_pilot.py
python -m pip install --no-index --no-deps --force-reinstall (Get-Item target\wheels\yalqun-0.1.0-cp313-cp313-win_amd64.whl).FullName
python benchmarks/pilot.py
```

Kurulum komutunu yalnız deneme için oluşturduğunuz ortamda çalıştırın. Diğer platformlarda yerel wheel adını kullanın. Paketleyici, manifestte izin verilen kaynakların geçici kopyasından çevrimdışı Cargo doğrulaması yapar. Git geçmişi gerektirmez. Bağımsız Rust istemcisi, yerel .crate arşivini açıp geçici bir projede derler ve temiz wheel ile üretilen `raw/pilot.csv` verisini denetler. `raw/rust-pilot.csv` ile karşılaştırın. İki sürücü de yalnız sağlanmış durum verisi kullanır. Hiçbir paket yayımlanmaz.

## Ölçüm

```powershell
python benchmarks/environment.py final
python benchmarks/run.py
```

Release wheel ve yukarıdaki sabitlenmiş bağımlılıklar gerekir. Komutların, süreç sonuçlarının ve kaynak özetinin kaydı `raw/commands.json` içindedir. Durum vektörleri tek tek geçici dizinlere üretilir. Büyük iş akışı yerel komutla veya CI içinde manuel `scale` seçeneğiyle başlatılır. GitHub büyük iş adımı yalnız ölçek ve okuyucu deneylerini çalıştırır.

| Bağımsız komut | Çıktı, yöntem |
|---|---|
| `python tests/test_cache_matrix.py` | `cache.json`, iki RID, iki kübit, 128 giriş, tarama ve referans modu ile her adımda eşitlik |
| `python benchmarks/compare.py` | `current-{phase2,index,large}.json`, değişmemiş `bench/phase2.py`, `bench/continuation.py` ve `bench/large.py` fonksiyonları. Deterministik sabit girişler. |
| `python benchmarks/adaptive.py` | `adaptive.json`, 16 kayıt, 8 kübit, 60 tur, üç tekrar, sıra dönüşümlü, seed 20261222, NumPy doğrulaması |
| `python benchmarks/scale.py` | `scale.json`, StdRng 20261222, çift geçişli norm, 20/24/26 kübit. Her işlem ayrı release süreci. Alt üçgen akışıyla verilen köşegen operatör, üreticinin norm toplamlarıyla sınanır. Diskte en az mantıksal boyutun iki katı ve 256 MiB boş RAM aranır. |
| `python benchmarks/readers.py` | `readers.json`, 8 × 16 MiB, RID’ye göre deterministik faz, her turda bariyer ve boş motor önbelleği, 32 toplam veya okuyucu başına 8 iş |
| `python benchmarks/fixture.py benchmarks/raw/local.json` | Yeni küçük örnek. Var olan dosyayı değiştirmez. Phase 2 baytları eski yazıcıyla önceden alındı. |

`state_reads` mantıksal genlik bloğu, `bytes_read` ve `segment_bytes` segment arayüzüne ulaşan baytları sayar. `device_io` bütün aygıt trafiğidir. Boş harita veri alınamadığını belirtir. RAM örneklemesi yaklaşık 2 ms, Windows'ta süreç tepe çalışma kümesi de kullanılır. `allocation_traffic` toplam ayırma trafiğidir. `max_request` en büyük tek istektir. İşletim sistemi önbelleği temizlenmez. Ham sonuç, kıyasların pay ve paydaları, sınırlamalar ve önceki başarısız girişimler için [rapora](../PHASE3_REPORT.md) bakın.

Aynı karşılaştırmayı ek iki etiketle çalıştırmak için aşağıdaki komutu kullanın.

```powershell
python -c "import sys;sys.path.insert(0,'benchmarks');import compare;compare.run('repeat2');compare.run('repeat3')"
```

## Phase 3 ek çalışması

[Ek rapordaki](../PHASE3_FOLLOWUP.md) ölçümler için aynı proje kökünde Windows veya Linux ortamını hazırlayın. Yerel paket oluştururken `scripts/package.py` önceki aynı adlı paketin üzerine yazabilir. İki sürümü karşılaştırırken önceki wheel'i ayrı bir dizinde tutun. Bu çalışmada Windows'ta ilk Phase 3 wheel'i `target/phase3-reference` altında korundu. Linux kontrolleri Ubuntu 26.04 WSL2 üzerinde kaynaklar ext4'e kopyalanarak çalıştırıldı. Aynı kaynaklar, Rust 1.85.0, maturin 1.16.0 ve Python 3.13 kullanıldı.

```powershell
python scripts/check.py
python scripts/package.py
python benchmarks/package_pilot.py
python -m pip install --no-index --no-deps --force-reinstall target/wheels/yalqun-0.1.0-cp313-cp313-win_amd64.whl
python benchmarks/large_math.py
python benchmarks/adaptive_extended.py
python benchmarks/paired.py target/phase3-reference/yalqun-0.1.0-cp313-cp313-win_amd64.whl target/wheels/yalqun-0.1.0-cp313-cp313-win_amd64.whl
python benchmarks/environment.py followup/final
```

Yalnız deneme ortamına kurun. Linux'ta platformunuza uygun dosyayı kullanın. Geniş matematik deneyi disk ve RAM kontrolü yapar. Adaptive deneyi geçici dizinde aynı anda en fazla bir veritabanı tutar. Dönüşümlü testte iki yerel wheel ayrı geçici dizinlerde kurulur. Eski ve yeni wheel farklı içerikte olmalıdır. Yeni deneyler `benchmarks/raw/followup` altına yazar. `scripts/check.py` ve `package_pilot.py` olağan `benchmarks/raw` çıktılarını kullanır. Çalışma sırasında Windows ve Linux JUnit dosyaları, CSV'ler ve konsol çıktıları ek çalışma dizinine ayrıca kopyalandı.

Apple Silicon tür kontrolü için Linux'ta `rustup target add aarch64-apple-darwin` ve `PYO3_CROSS_PYTHON_VERSION=3.13 cargo check --locked --workspace --all-features --all-targets --target aarch64-apple-darwin` çalıştırıldı. Yerel macOS testinin yerine geçmez.

### Platformlar arası aktarım

İlk sistemde `python benchmarks/handoff.py create benchmarks/raw/trial` çalıştırın. Hedef dizin yeni olmalıdır. Kapatılmış örnek dizinini ikinci sistemde aynı göreli konuma kopyalayın. İkinci sistemde `python benchmarks/handoff.py update benchmarks/raw/trial` çalıştırın. Oluşan `second` dizinini ve `outcome.json` dosyasını ilk sisteme geri aktarın. İlk sistemde `python benchmarks/handoff.py verify benchmarks/raw/trial` çalıştırın. Ters yön için ayrı bir deneme dizini seçin. İki tarafta aynı paylaşılan dizin kullanıldığında kopyalama gerekmez. Sürücü, veritabanını yeni geçici çalışma dizininde açar. Bu adımlar yalnız kendi ürettiği sentetik örnek içindir.
