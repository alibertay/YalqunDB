# YalqunDB

[Python SDK](python/PYPI.md) | `python -m pip install yalqun`

*Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.*

**Phase 3 · 22 Aralık 2026 · Deneysel embedded sürüm**

[Son doğrulama ve paketler](PHASE3_FOLLOWUP.md) · [Araştırma pilotu](RESEARCH_PILOT.md) · [İlk doğrulama raporu](PHASE3_REPORT.md) · [İlerleme ve Phase 2 envanteri](PHASE3_PROGRESS.md) · [Deney komutları](benchmarks/README.md) · [Dosya biçimi](FORMAT.md) · [Kurtarma](RECOVERY.md)

Yerel kontrol için Python ortamında `python scripts/check.py` çalıştırın. Rust çekirdeği büyük vektörleri `insert_stream` ile bloklar halinde alabilir. X/Y ve özel bazlarda çok kübitli tek sonuç marjinalleri, Pauli varyansı ve yoğun Hermit hesapları sınırlı tampon kullanır. Maliyet tabanlı adaptive politika isteğe bağlıdır.

Kayıtlı sorgular artık iç içe koşulları, paylaşılan kısmi indeksleri ve `observation<n>` sütunlarını kullanabilir. [Yeni sorgu örnekleri](YQL_REFERENCE.md) ve [SDK karşılaştırmaları](tests/test_continuation.py) için ilgili dosyalara bakın.

YalqunDB dışarıda hazırlanmış bir kuantum durumunu saklar. Kayıtlı fonksiyonlarla ürettiği alanları yeni koşullarla sorgular. Örnekte `p00` yazma sırasında hesaplanır. Okumada `selected` bu değer ve güncel eşiği karşılaştırır. Devre çalıştırma, simülasyon ve fiziksel qubit saklama kapsam dışıdır.

[Kapsamlı değerlendirme ve öneriler](YALQUNDB_DEGERLENDIRME.md) · [Tarayıcıda okunabilir rapor](YALQUNDB_DEGERLENDIRME.html)

[Phase 2 ilerleme günlüğü](IMPLEMENTATION_PROGRESS.md) · [Son doğrulama](FINAL_REPORT.md) · [Performans](BENCHMARKS.md)

## Belgeler

- [Mimari](ARCHITECTURE.md), [Yalqun Query Language](YQL_REFERENCE.md), [kuantum tipleri](QUANTUM_TYPES.md)
- [Koşullu depolama](CONDITIONAL_STORAGE.md), [durum bağlamı](STATE_CONTEXT.md), [önbellek](DEPENDENCY_CACHE.md)
- [Depolama biçimi](STORAGE_FORMAT.md), [işlemler](TRANSACTIONS.md), [Rust](RUST_SDK.md) ve [Python](PYTHON_SDK.md)

[Bell durumu örneği](examples/bell.yql) aynı kuantum durumunda bir stored ve bir virtual koşullu alan tanımlar. [Python örneği](PYTHON_SDK.md) bunları sabit bağlamda okur, beklenen değeri alır ve bir qubit ölçüldüğünde diğerinin tutarlı kaldığını doğrular.

### İlk doğrulama noktasının arşivi

[Çalışan tanımlar](examples/experiment.yql) · [Python örneği](examples/experiment.py) · [Rust örneği](tests/embedded.rs) · [Ölçümler](docs/report.md) · [Görev günlüğü](docs/tasks.md) · [Açık kararlar](docs/decisions.md)

## Çalıştırma

Bu çalışma dizininde hazır sanal ortamla PowerShell üzerinden şu komut yeterli.

```powershell
.venv/Scripts/python examples/experiment.py
```

Temiz bir ortamda Rust 1.85, Python 3.13 ve platforma uygun derleyiciyle proje kökünden kurulabilir. Windows'ta MSVC kullanıldı.

```powershell
python -m venv .venv
$env:VIRTUAL_ENV = (Resolve-Path .venv).Path
.venv/Scripts/python -m pip install maturin numpy pytest psutil
.venv/Scripts/maturin develop -m python/Cargo.toml --release --locked
.venv/Scripts/python examples/experiment.py
cargo test --workspace --all-features --locked
.venv/Scripts/python -m pytest -q --basetemp=target/pytest-yq08
.venv/Scripts/python bench/phase2.py
```

Örnek geçici bir dizin kullanır. Kalıcı kullanım için aşağıdaki kodu proje kökünde yeni bir veritabanıyla çalıştırın. Kaydı her açılışta tekrarlamak yeni bir katalog sürümü oluşturur.

```python
import numpy as np
from yalqun import Database

db = Database.open("experiments.ydb")
try:
    version = db.register_file("examples/experiment.yql")
    state = np.full(4, 0.5, dtype=np.complex128)
    rid = db.execute("save", state=state, threshold=0.20)
    assert db.execute("selected_runs") == [{"@rid": rid, "p00": 0.25}]
    reads = db.stats()["state_reads"]
    db.execute("change_threshold", id=rid, value=0.30)
    assert db.execute("selected_runs") == []
    assert db.execute_version(version, "by_probability", min=0.25) == [{"@rid": rid}]
    assert db.stats()["state_reads"] == reads
finally:
    db.close()
```

## Yalqun Query Language

- Her kayıtta bir tablo ve sorgularını içeren tam bir tanım verilir. `execute` aktif sürüme, `execute_version` açıkça seçilen tanıma bağlanır. Sürüm seçimi güncel veriyi kullanır. Hesaplanmış alan ve varsayılan değerli yazılabilir alan eklenebilir. Geçiş politikaları mimari belgesindedir.
- Kullanılabilir tipler `rid`, `bool`, `i64`, `f64`, `ref`, `probability`, `observation<n>` ve `statevector<n>`. Vektör düz, hizalı, bitişik, yerel bayt sıralı NumPy complex128 dizisidir. Complex64 girdisi ana durum için genişletilir. Girdi yalnız çağrı boyunca ödünç alınır. Aynı anda başka bir iş parçacığından değiştirmeyin. Toplam norm karesinde mutlak tolerans 1e-12. Sağdaki bit q[0]. Bit genişliği 1–40, gerçek sınır RAM ve disk kapasitesine bağlı.
- `stored` bağımlılık değişiminde, `virtual` okumada üretilir. Koşullar, `>=`, `probability`, INSERT, UPDATE ve filtreli SELECT desteklenir. Güncellemede belirtilmeyen alan korunur. Vektörün kendisi SELECT çıktısı olamaz.
- Dallanma için aşağıdaki deneysel sözdizimi örnek dosyaya eklenebilir. Aynı RID üzerindeki korumalar önceki kayıtlı alanları görür. Varsayılan `first` ilk eşleşmeyi seçer. `all` bütün eşleşmeleri birleştirir. Aynı alana farklı değerler yazılırsa işlem `Conflict` ile iptal edilir.

```text
query adjust(id: rid, low: probability, high: probability, fallback: probability) {
    Experiment(id).update first {
        when p00 >= high => (threshold: high)
        when p00 >= low => (threshold: low)
        otherwise => (threshold: fallback)
    }
}
```

## Kalıcılık ve sınırlar

`state.seg` değişmez vektör bloklarını, `delta.wal` katalog sürümlerini ve RID başına değişen alanları tutar. Vektör blokları diske yazılıp eşitlendikten sonra WAL kaydı eşitlenir. Ardından satır ve indeks yayımlanır. Commit sonucu belirsizse tanıtıcıyı kapatıp yeniden açın ve sonucu kontrol edin. Kör tekrar çift kayda yol açabilir.

Açılışta son eksik WAL çerçevesi kesilir. Tam çerçevede CRC hatası açılışı durdurur. RID dizini ve indeksler bellekte yeniden oluşturulur. Her dizin aynı anda tek açık motor tarafından kullanılır. Paylaşılan oturumlar, geri alınabilir işlem grupları, ayarlanabilir bloklar ve değişmez durum dalları desteklenir. Yazmalar aynı motorda sırayla çalışır. `reader()` son işlenmiş veriyi bağımsız bir okuyucuda sabitler. Dosyaların tam kopyasını `snapshot` ile alın. WAL geçmişini ve sahipsiz blokları ayıklayarak yeni bir dizin oluşturmak için [compact_into](STORAGE_FORMAT.md) kullanın. Kaynak değişmeden kalır. Kalıcı biçim deneysel olduğu için tek kopyası burada bulunan kritik verilerle kullanmayın.
