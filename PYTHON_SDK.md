# Python SDK • yalqun

Use `Database.open(path)` as a context manager in 0.1.1 to close the handle on exit. A separate `with db.transaction("global"):` controls commit and rollback. Select a bit string for a conditional read. Supply a normalized NumPy complex128 vector to preserve precision. The Python database forwards public operations to the Rust binding under a lock. Raw engine internals and direct begin/commit/rollback are intentionally hidden. Use the transaction helper. The SDK accepts states from external runtimes and does not execute quantum circuits.

Kurulum [README](README.md) içinde. API'nin çalışan örnekleri [test dosyasında](tests/test_phase2.py).

```python
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
from yalqun import Database

with TemporaryDirectory() as folder:
    db = Database.open(Path(folder) / "bell.ydb")
    db.register_file("examples/bell.yql")
    v = np.array([1, 0, 0, 1], np.complex128) / np.sqrt(2)
    rid = db.execute_in("global", "add", v=v)
    with db.transaction("11"):
        assert db.execute("read")[0]["value"] == 20
    assert np.isclose(db.expected_value("read", rid, "state", "value"), 15)
    print(db.sample_values("read", rid, "state", "value", shots=8, seed=7))
    db.retain(rid, 4)
    bit = db.measure("replace", rid, "state", [0], seed=7)
    assert db.sample(rid, "state", [1], shots=3) == [bit] * 3
    db.close()
```

Tek boyutlu hizalı, bitişik ve yerel byte sıralı complex128 ödünç alınır. Complex64 ana durum girdisi complex128'e genişletilir. Norm denetimi 1e-12 olarak kalır. Düşük hassasiyetli kaynak yuvarlama hatası nedeniyle reddedilebilir. Gerekliyse kullanıcı açıkça daha yüksek hassasiyette normalize etmelidir.

`from_qiskit` Statevector.data alır. `from_cirq` mevcut final_state_vector veya dizi, `from_pennylane` hazır dizi alır. Son ikisinde ilk telin Yalqun'daki q[0] olması için eksen sırası çevrilir. İlk teli en yüksek bit olarak tutmak için first_wire="msb_first" verin. Çerçeve ithalatı ve devre yürütme yoktur.

`condition_source` açıklamalı Python karşılaştırmalarını ve iç içe and/or koşullarını aynı derleyiciye giden metne çevirir. Örneğin `condition_source("def enough(x: probability, y: probability) -> bool: return x >= y")` sonucunu tablo tanımının önüne ekleyin. Genel Python ifadeleri, dekoratörler ve callback çalıştırılmaz.

`profile` sonuç ve sayaç farklarını, `explain` planı verir. `attach_counts` ile önceden üretilmiş sayım eklenir. `observed_probability` aynı kaydın frekansına erişir. NumPy dizi erişimi ve Qiskit kontrolü için [testler](tests/test_phase2.py).

## Yeni giriş ve okuma yöntemleri

`Observation.counts(bits, counts)`, `distribution(values)`, `sparse(bits, values)`, `single(array)`, `density(matrix, tol)` ve `stabilizer(generators)` hazır veri alır. Seyrek değerler (gerçek, sanal), üreteçler (X maskesi, Z maskesi, negatif) demetleridir. `single` complex64 hassasiyetini korur. `observation_field` işlem bağlamındaki değerin bağımsız kopyasını verir.

`partial_trace` listelenen eksenleri tutar. `inner_product`, `correlation`, `hermitian`, `norm` ve `shannon` Rust hesaplarını kullanır. Özel baz için 2×2 complex128 NumPy matrisinin sütunları baz ketleridir. `sample_rows` her atışta (etiket, satır) döndürür. `function_source` açıklamalı saf skaler ifadeyi tipli YQL işlevine çevirir. Fonksiyon çağrıları, öznitelikler ve dekoratörler reddedilir. [Çalışan örnekler](tests/test_continuation.py).

[İki SDK arasında dosya testi](tests/test_interop.py) için Rust araçları da kurulu olmalıdır. Bu test Rust örneğini çalıştırıp Python ile aynı dizini açar. `db.distribution(query, rid, state, field)` skaler koşullu sonuçları sözlük olarak döndürür. `all_values` i64 alanları için korunur.

## Yapılandırılmış gözlemler

`Observation.mps(sites, truncation=None)` en düşük qubit'ten başlayarak site başına iki adet iki boyutlu complex128 NumPy dizisi alır. `truncation=(discarded_weight, max_bond)` isteğe bağlıdır. `Observation.network(sites)` her sitede bağ numaralarını ve tek boyutlu complex128 dizisini, `Observation.product(factors)` ayrı vektörleri, `Observation.z_stabilizer(signs)` işaretleri alır.

`obs.with_estimates({3: 0.03})` Z sonucu 3 için kullanıcının belirttiği mutlak olasılık hata tahminini yeni gözleme ekler. `obs.metadata()` gösterimi, hassasiyeti, genişliği, desteklenen işlemleri, kesme bilgisini ve bildirilen tahminleri döndürür. [Bağ boyutu iki olan örnek](tests/test_continuation.py) hem Python hem Rust ile açılır.

## Şema geçişi ve bağımsız okuma

`db.register_backfill(source, {1: {"p": 0.5}, 2: {"p": 0.8}})` her canlı RID için yeni zorunlu skaler alanları aynı işlemde ekler. Örnek iki canlı satır ve tek yeni `p` alanı varsayar. Eksik veya geçersiz değer işlem grubunu reddeder. `db.policies("background", "preserve")` ile yeni tanımı kaydettikten sonra `worker = db.migrate_background(batch=8)` çağrılabilir. `worker.result()` işçinin tamamladığı satır sayısını verir veya hatayı iletir. İşçi başlamadan önce iptal edilebilir. Katalog sürümü değişirse işçi Conflict döndürür. Tamamlanmadan motoru kapatmayın.

`db.reader()` ayrı kilitli bir okuyucu üretir. Yalnızca skaler argüman alan sorguların Rust bölümünde Python kilidi serbest bırakılır. NumPy verisi ödünç alındığında kilit korunur. `db.compact_into(path)` yeni bir dizin oluşturur. Kaynağı ve okuyucuları ayrı ayrı `close()` ile kapatın.

`Database.open(path, observation_limit=256 << 20)` gözlem bütçesini bayt cinsinden alır. `db.stats()["observation_charge"]` hesaplanan tutardır. `db.profile(name, **kwargs)` sonucundaki `allocations` ve `allocated_bytes` Rust motorunu kapsar. `duration_ns` SDK dönüşümünü de kapsar. `device_io` aygıt bazında tüm süreçlerin trafiğini, `bytes_read` motorun segmentten istediği baytları verir. [Geçiş, hata ve okuyucu testleri](tests/test_remaining.py).

## Phase 3

`db.configure_adaptive("cost", 65536)` maliyet tabanlı kararı yalnız adaptive alanlarda açar. `rows, counters = db.profile("read")` çağrısında `counters["adaptive"]` bütçe, kullanım ve nedenleri, `counters["coalesced"]` eşzamanlı devralmaları verir. `"fixed"` varsayılandır. Doğrulamada `db.reference_mode(True)`, `db.force_scan(True)` ve `db.configure_cache(0)` birlikte kullanılabilir. [İki kayıtlı örnek](tests/test_cache_matrix.py) ve [dahili pilot](benchmarks/pilot.py).

## Harici operatörler ve pilot

C sıralı bir `complex128` kare matrisi `db.hermitian(1, "v", matrix, True)` ile varyans için kullanabilirsiniz. Son parametre `False` olursa beklenti hesaplanır. Bitişik olmayan matrisler için eski dönüştürme yolu ve 1024 satır sınırı korunur. Büyük bir matrisi genliklerle aynı veritabanında saklamak gerekmez. Ayrı NumPy dosyalarında tutulan alt üçgeni belleğe eşleyerek okuyabilirsiniz.

```python
import numpy as np

rows, cols, values = [
    np.load(path, mmap_mode="r", allow_pickle=False)
    for path in ("rows.npy", "cols.npy", "values.npy")
]
mean = db.expectation_hermitian_stream(1, "v", 32, rows, cols, values)
```

Bu örnek 5 kübit içindir. Satır ve sütun dizileri `uint64`, değerler `complex128` olmalı. Diziler aynı uzunlukta, tek boyutlu ve satır-sütun çiftleri kesin artan sırada olmalıdır. Her satır numarası sütun numarasından büyük veya eşit olmalıdır. Üst üçgen eşlenik simetriden elde edilir. Bulunmayan katsayılar sıfır kabul edilir. Kaynak dosyalarını okuma sırasında değiştirmeyin. Girdi saklama ve sürüm takibi çağırana aittir.

[Çevrimdışı araştırma pilotu](RESEARCH_PILOT.md)
