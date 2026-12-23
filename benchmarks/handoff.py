"""Exchange closed synthetic stores between hosts. Keep the originals unchanged."""
import argparse
import json
import platform
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from yalqun import Database


def run(stage, folder):
    v = np.array([1,0,0,1j],complex)/np.sqrt(2)
    with TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        if stage=="create":
            folder.mkdir()
            db = Database.open(tmp/"source")
            db.register_file("examples/bell.yql")
            db.execute_in("global","add",v=v)
            draws = db.sample(1,"state",[0,1],shots=32,seed=2026)
            db.snapshot(tmp/"export")
            db.close()
            shutil.copytree(tmp/"export",folder/"first")
            (folder/"sample.json").write_text(json.dumps(draws))
            return dict(draws=draws)
        if stage=="update":
            shutil.copytree(folder/"first",tmp/"first")
            db = Database.open(tmp/"first")
            np.testing.assert_allclose(db.state(1,"state"),v)
            assert db.sample(1,"state",[0,1],shots=32,seed=2026)==json.loads((folder/"sample.json").read_text())
            with db.transaction("11"):
                assert db.execute("read")==[{"@rid":1,"value":20,"other":20}]
            db.attach_counts(1,"shots",2,{0:1,3:3})
            result=db.measure("replace",1,"state",[0],seed=42)
            db.compact_into(tmp/"second")
            db.close()
            shutil.copytree(tmp/"second",folder/"second")
            (folder/"outcome.json").write_text(json.dumps(result))
            return dict(outcome=result)
        expected=json.loads((folder/"outcome.json").read_text())
        shutil.copytree(folder/"second",tmp/"second")
        for _ in range(2):
            db = Database.open(tmp/"second")
            assert db.outcome(1,"state")==expected
            assert db.observed_probability(1,"shots",3)==.75
            assert abs(db.probability(1,"state",[0,1],"Z",3*expected)-1)<1e-12
            db.close()
        return dict(outcome=expected,reopens=2)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage",choices=("create","update","verify"))
    parser.add_argument("folder",type=Path)
    args=parser.parse_args()
    report=run(args.stage,args.folder)
    report.update(stage=args.stage,platform=platform.platform(),python=platform.python_version())
    print(json.dumps(report))
