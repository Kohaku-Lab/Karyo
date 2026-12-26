use karyo::creature::calls::Calls;
use karyo::creature::vocab::CallEnd;

fn main() {
    let mut calls = Calls::default();
    // answer, ordered, notify, refused, after
    let _look = calls.add(1, false, true, false, vec![]);
    let fern = calls.add(1, true, true, false, vec![]);
    let _moss = calls.add(1, true, true, false, vec![]);

    println!("begin: {:?}", calls.start_ready(1));
    calls.end(fern, CallEnd::Ok);
    println!("then:  {:?}", calls.start_ready(1));
}
