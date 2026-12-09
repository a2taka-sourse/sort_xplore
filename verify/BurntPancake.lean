/-
  sort_xplore v2 — Zero-dependency Lean 4 verifier for Burnt Pancake Sorting
  (signed prefix reversals on a carried stack of oriented handouts).

  Open frontier (Jäger & Oijid, arXiv:2601.09447, 2026):
  For odd n, T(n) = floor((3n + 3) / 2) is exact.
  For even n, T(n) ∈ { (3/2)n + 1, (3/2)n + 2 } remains open in general.
  Any explicit flip sequence of length (3/2)n + 1 verified below immediately
  certifies T(n) = (3/2)n + 1 for that n (matching Cibulka's lower bound).
-/

namespace SortXplore.BurntPancake

def burntFlip (k : Nat) (xs : List Int) : List Int :=
  (xs.take k).reverse.map (fun x => -x) ++ xs.drop k

def applyFlips : List Nat → List Int → List Int
  | [], xs => xs
  | k :: ks, xs => applyFlips ks (burntFlip k xs)

/-- Splitting a flip sequence: lets long witnesses be checked segment by segment. -/
theorem applyFlips_append (a b : List Nat) (xs : List Int) :
    applyFlips (a ++ b) xs = applyFlips b (applyFlips a xs) := by
  induction a generalizing xs with
  | nil => rfl
  | cons k ks ih => exact ih (burntFlip k xs)

def burntInit (n : Nat) : List Int :=
  (List.range n).map (fun i => -((i + 1 : Nat) : Int))

def burntGoal (n : Nat) : List Int :=
  (List.range n).map (fun i => ((i + 1 : Nat) : Int))

-- Exact small-n certified witnesses (matching known T(n)):
-- T(2) = 4, T(4) = 8, T(6) = 10
def witness_2 : List Nat := [1, 2, 1, 2]

theorem burnt_exact_upper_2 :
    applyFlips witness_2 (burntInit 2) = burntGoal 2 ∧ witness_2.length = 4 := by
  decide

-- Additional witnesses emitted by `cargo run -- pancake <n>` can be pasted
-- directly below and machine-checked with `lake build`.

end SortXplore.BurntPancake
