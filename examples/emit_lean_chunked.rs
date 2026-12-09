//! Emit a segmented Lean 4 certificate for the even-n Pierre witness:
//! intermediate stacks are written out every `chunk` flips, each segment is checked
//! by `decide`, and `applyFlips_append` glues the segments together.
use sort_xplore::bundle::{burnt_flip, burnt_init};
use sort_xplore::pierre::pierre_even_witness;

fn list_int(v: &[i32]) -> String {
    format!("[{}]", v.iter().map(|x| if *x < 0 { format!("-{}", -x) } else { x.to_string() }).collect::<Vec<_>>().join(", "))
}
fn list_nat(v: &[usize]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n: usize = args.next().unwrap().parse().unwrap();
    let chunk: usize = args.next().map(|s| s.parse().unwrap()).unwrap_or(16);
    let w = pierre_even_witness(n).expect("no witness");
    let segs: Vec<&[usize]> = w.chunks(chunk).collect();
    let m = segs.len();
    let ns = format!("Cert{n}");
    println!("import BurntPancake\nopen SortXplore.BurntPancake\nnamespace {ns}\nset_option maxRecDepth 100000\n");
    let mut st = burnt_init(n);
    for (i, seg) in segs.iter().enumerate() {
        for &k in *seg { st = burnt_flip(&st, k); }
        let prev = if i == 0 { format!("(burntInit {n})") } else { format!("st{}", i - 1) };
        println!("def seg{i} : List Nat := {}", list_nat(seg));
        if i + 1 < m {
            println!("def st{i} : List Int := {}", list_int(&st));
            println!("theorem step{i} : applyFlips seg{i} {prev} = st{i} := by decide\n");
        } else {
            println!("theorem step{i} : applyFlips seg{i} {prev} = burntGoal {n} := by decide\n");
        }
    }
    let concat = (0..m).map(|i| format!("seg{i}")).collect::<Vec<_>>().join(" ++ ");
    println!("def witness : List Nat := {concat}\n");
    let steps = (0..m).map(|i| format!("step{i}")).collect::<Vec<_>>().join(", ");
    println!("theorem witness_length : witness.length = {} := by decide\n", 3 * n / 2 + 1);
    println!("theorem burnt_minus_identity_{n} :\n    applyFlips witness (burntInit {n}) = burntGoal {n} ∧ witness.length = {} := by\n  refine ⟨?_, witness_length⟩\n  simp only [witness, List.append_assoc, applyFlips_append, {steps}]\n", 3 * n / 2 + 1);
    println!("end {ns}");
}
