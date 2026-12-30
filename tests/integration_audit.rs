#![cfg(target_os = "linux")]
use atlas_kernel::{
    Id,
    agents::Role,
    router::{Backend, Host, Ticket, bridge::Bridge},
    skills::legacy::Query,
};
use serde_json::json;
#[test]
fn agy_and_long_name_agree() {
    let rows = |host: &str| {
        let q:Query=serde_json::from_value(json!({"host":host,"role":"elite-coder","stage":"CODED","archetype":"bugfix","interactive":false,"has_ambiguity":false})).unwrap();
        serde_json::to_value(q.rows()).unwrap()
    };
    assert_eq!(rows("agy"), rows("antigravity"));
    assert_eq!(rows("agy").as_array().unwrap().len(), 2);
}
#[test]
fn invalid_receipt_does_not_discard_later_siblings() {
    let t = Ticket {
        role: Role::EliteCoder,
        host: Host::Claude,
        model: "test".into(),
        family: "test".into(),
        tokens: 10,
    };
    let work = [1, 2, 3].map(|x| (&t, Id::digest(&[x]), "p"));
    let mut input = String::new();
    for (i, (_, id, _)) in work.iter().enumerate() {
        let usage = (i > 0).then(|| json!({"input":1,"cache_write":0,"cache_read":0,"output":1}));
        input += &format!(
            "{}\n",
            json!({"model":"test","host":"claude","request":id,"session":id,"body":"ok","usage":usage})
        );
    }
    let mut bridge = Bridge {
        input: input.as_bytes(),
        output: vec![],
        parallel: true,
    };
    let mut saved = vec![];
    let result = bridge.deliver(0, &work, &mut |receipt| {
        let a = receipt.unwrap();
        if a.usage.is_none() {
            return Err("missing".into());
        }
        saved.push(a.reply.request);
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(saved, [work[1].1, work[2].1]);
}
