import csv
import runpy
from pathlib import Path
import numpy as np
import pytest

pilot = runpy.run_path(str(Path(__file__).resolve().parents[1]/"benchmarks/research_pilot.py"))["pilot"]


@pytest.mark.parametrize("dtype",[np.complex64,np.complex128])
def test_external_pilot_input(tmp_path,dtype):
    source = tmp_path/"external.npy"
    export = tmp_path/"result.csv"
    np.save(source,np.array([1,2,1j,2j],dtype=dtype)/np.sqrt(dtype(10)))
    original=source.read_bytes()
    pilot(source,export,[.4,.7],1)
    assert source.read_bytes()==original
    rows=list(csv.DictReader(export.read_text().splitlines()))
    assert [x["selected"] for x in rows]==["True","True","False","True"]
    assert [x["blocks"] for x in rows]==["1","1","0","0"]
    with pytest.raises(FileExistsError):
        pilot(source,export,[.5],0)
    np.save(source,np.zeros(4,dtype=dtype))
    with pytest.raises(ValueError, match="norm"):
        pilot(source,tmp_path/"invalid.csv",[.5],1)
    assert not (tmp_path/"invalid.csv").exists()
