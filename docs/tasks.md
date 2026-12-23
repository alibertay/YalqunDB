# Uygulama günlüğü • 22 Aralık 2026

İlk doğrulama sınırı YQ-08. Testler proje kökünden çalıştırılır. Python komutları için [kurulum](../README.md) sonrasında sanal ortamın python yürütücüsünü kullanın.

| Görev | Değişen dosyalar | Doğrulama | Sonuç ve açık sınır |
|---|---|---|---|
| YQ-01 | Cargo.toml, Cargo.lock, .gitignore, src/lib.rs, python/Cargo.toml, python/src/lib.rs, docs/decisions.md | `cargo test distinct_errors` | Geçti. Temel hata ayrımı mevcut. Tip kümesi örnekle sınırlı, option yok. |
| YQ-02 | src/parser.rs, src/lib.rs, examples/experiment.yql | `cargo test versions` | Geçti. Blok ve kısa biçim eşdeğer. Tek tablo, ASCII tanımlayıcı, tam kaynak kaydı. |
| YQ-03 | src/ir.rs, src/parser.rs, src/lib.rs | `cargo test dependencies` | Geçti. Cycle ve ForbiddenWrite reddedildi. Eşik planı state okumuyor. Program başına en fazla 1.024 komut, paralel planlama yok. |
| YQ-04 | src/vm.rs, src/lib.rs, src/parser.rs, src/ir.rs, src/db.rs, tests/branches.rs | `cargo test branches` | Geçti. İlk aşamada VM dal testleri yapıldı. SDK bağlandıktan sonra aynı RID için kayıtlı FIRST, ALL, OTHERWISE ve çakışma geri alması iki modda doğrulandı. Referans yürütücü aynı IR'ı özyinelemeli değerlendirir. |
| YQ-05 | Cargo.toml, Cargo.lock, src/lib.rs, src/dense.rs | `cargo test basis` | Geçti. Boyut, sonluluk, norm ve 01/10 ayrımı sınandı. Yalnız dense complex128 ve tek baz olasılığı. |
| YQ-06 | src/storage.rs, src/lib.rs | `cargo test recovery` | Geçti. RID korunuyor. Yarım WAL görünmüyor. Tek açık motor, işlem başına tek RID, WAL ve segment büyümesi sınırsız. |
| YQ-07 | src/db.rs, src/lib.rs, python/src/lib.rs, python/pyproject.toml, python/py/yalqun/__init__.py, tests/embedded.rs, tests/test_python.py, examples/experiment.py, .gitignore | `cargo test --test embedded` ve `python -m pytest -q --basetemp=target/pytest-yq08` | Geçti. Ortak dosya iki SDK’da aynı sonuçları verdi. Tampon ömrü ve ani süreç çıkışı sınandı. Yerel SDK, Python callback yok. |
| YQ-08 | src/db.rs, tests/index.rs, bench/run.py, bench/results.json, README.md, docs/report.md, docs/tasks.md | `cargo test --test index`, `python examples/experiment.py`, `python bench/run.py` | Geçti. Sıralı indeks ve tarama eşleşti. Sıcak ve yeniden açılış ölçümleri [raporda](report.md). OS önbelleği korunuyor. |

Toplu denetimde `cargo test --workspace --locked` 9 Rust testi, pytest 3 Python testi geçirdi. `cargo fmt --all -- --check` ve `cargo clippy --workspace --all-targets -- -D warnings` başarılı.

## Sonraki görevlerin kabul planı

Aşağıdaki özellikler uygulanmadı. [Karar önerileri](decisions.md) bunlara başlamadan kesinleştirilmeli.

| Sıra | Geliştirme ve doğrulama |
|---|---|
| YQ-09 | Sabit baz bağlamını, görünürlük ve alan farklarını aynı sürümde uygula. 01 içinde silme 11'i korumalı, GLOBAL ikisini kaldırmalı. Çakışan strict farklar atomik reddedilmeli. |
| YQ-10 | SAMPLE sonucunu WAL'a ekle. Ortak durum güncellemesi ve immutable dallanmayı uygula. Recovery yeni çekiliş yapmamalı, ana sürüm korunmalı. |
| YQ-11 | Sıralı indeksi bitmap, bütçeli ROBDD ve sürümlü sonuç önbelleği ile genişlet. Bütçe taşınca ifadeye dön. Tarama eşitliği ve eski sonuç sızıntısını sına. |
| YQ-12 | ref, weak, owned, inverse ve kalıcı reaktif iş kuyruğu ekle. Geri almanın ilişkileri ve toplamları koruduğunu, kurtarılan işin bir kez etkili olduğunu doğrula. |
| YQ-13 | OCC, kilitler ve partition koordinasyonu ekle. RID çakışması, bağımsız gruplar, phantom, write skew, en fazla üç deneme ve çapraz geri almayı sına. |
| YQ-14 | Checkpoint, snapshot, restore, tek dosya aktarımı ve sürüm geçişleri ekle. Lazy migration, preserve ve yeni dizinde aynı sonuçları doğrula. |
| YQ-15 | Yeni gösterimler ve I/O yolları için destek matrisi oluştur. Bellek sınırını, desteklenmeyen işlemi ve açık izin gerektiren kayıplı dönüşümü sına. |
| YQ-16 | Native derleme ve kanıtlanmış güvenli command WAL için VM, native ve recovery çıktıları ile hata kodlarını karşılaştır. |
| YQ-17 | yalqund, yalqun CLI, yalqun:// ve iki SDK'nın uzak çalışma modunu geliştir. Kayıtlı sorguları embedded ve sunucu kiplerinde karşılaştır. |
