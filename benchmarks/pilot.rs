//! Independent client built against the unpacked local crate.
use yalqun::{
    dense::Complex128 as C,
    quantum::{Basis, Operation},
    *,
};
fn main() -> Result<()> {
    let path = std::env::args().nth(1).ok_or(Error::Missing)?;
    let mut db = Database::open(&path)?;
    let source = "table T{stored state:statevector<2> stored t:probability}
query add(v:statevector<2>,n:probability)=>T.insert(state:v,t:n)
query update(i:rid,n:probability)=>T(i).update(t:n)";
    db.register(source)?;
    let v = [
        C::new(1., 0.),
        C::new(2., 0.),
        C::new(0., 1.),
        C::new(0., 2.),
    ]
    .map(|z| z / 10f64.sqrt());
    db.execute(
        "add",
        &[
            ("v", Input::State(&v)),
            ("n", Input::Scalar(Value::Prob(0.4))),
        ],
    )?;
    drop(db);
    let mut db = Database::open(&path)?;
    db.register(&format!(
        "{source}
query phase()=>T when probability(state,q[1],basis:X,result:+)>t select @rid
query y()=>T when probability(state,q[1],basis:Y,result:+)>t select @rid"
    ))?;
    println!("rid,basis,threshold,actual,selected,blocks");
    for threshold in [0.4, 0.7] {
        if threshold > 0.5 {
            db.execute(
                "update",
                &[
                    ("i", Input::Scalar(Value::Rid(1))),
                    ("n", Input::Scalar(Value::Prob(threshold))),
                ],
            )?;
        }
        for (name, basis) in [("phase", Basis::X), ("y", Basis::Y)] {
            let old = db.stats().state_reads;
            let (Output::Rows(rows), _) = db.profile(Scope::Auto, name, &[])? else {
                return Err(Error::Type);
            };
            let Value::Prob(p) = db.inspect(1, "state", &Operation::Marginal(vec![1], basis, 0))?
            else {
                return Err(Error::Type);
            };
            let selected = !rows.is_empty();
            if selected {
                assert_eq!(rows, vec![vm::Row::from([("@rid".into(), Value::Rid(1))])]);
            }
            println!(
                "1,{basis:?},{threshold},{p},{selected},{}",
                db.stats().state_reads - old
            );
        }
    }
    Ok(())
}
