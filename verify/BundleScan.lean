/-
  sort_xplore v2 — the bundle state depends only on the set of delivered sheets.

  The carrier holds a bundle `b` (top to bottom, no repeated sheets). Delivering a sheet
  erases it and keeps the rest in order. Whatever order the sheets `ds` were delivered in,
  the remaining bundle is `b` with those sheets filtered out. Hence the flips for the next
  sheet `j` (sheets above `j` in the remaining bundle) depend only on the delivered set,
  which is what lets the joint routing x bundle DP use the Held-Karp state `(S, i)`.
-/

namespace SortXplore.BundleScan

/-- Remaining bundle after delivering `ds` in that order. -/
def remaining (b : List Nat) : List Nat → List Nat
  | [] => b
  | d :: ds => remaining (b.erase d) ds

/-- Flips needed to pull `j` out of a bundle: the sheets above it. -/
def flipsFor (b : List Nat) (j : Nat) : Nat := (b.takeWhile (· != j)).length

/-- Total flips when delivering `order` from bundle `b`. -/
def scanFlips (b : List Nat) : List Nat → Nat
  | [] => 0
  | j :: js => flipsFor b j + scanFlips (b.erase j) js

theorem remaining_eq_filter (ds : List Nat) :
    ∀ b : List Nat, b.Nodup → remaining b ds = b.filter (fun x => !ds.contains x) := by
  induction ds with
  | nil =>
    intro b _
    simp only [remaining, List.contains_nil, Bool.not_false]
    exact (List.filter_eq_self.mpr (fun _ _ => rfl)).symm
  | cons d ds ih =>
    intro b hb
    simp only [remaining]
    rw [ih (b.erase d) (hb.erase d), List.Nodup.erase_eq_filter hb, List.filter_filter]
    apply List.filter_congr
    intro x _
    simp only [List.contains_cons]
    cases h1 : (x == d) <;> cases h2 : ds.contains x <;> simp_all

/-- The flips for the next sheet depend only on the delivered set: two delivery
    histories with the same membership give the same count. -/
theorem flips_depend_only_on_set (b : List Nat) (hb : b.Nodup) (ds es : List Nat)
    (hset : ∀ x, ds.contains x = es.contains x) (j : Nat) :
    flipsFor (remaining b ds) j = flipsFor (remaining b es) j := by
  rw [remaining_eq_filter ds b hb, remaining_eq_filter es b hb]
  have : (fun x => !ds.contains x) = (fun x => !es.contains x) := by
    funext x; rw [hset x]
  rw [this]

end SortXplore.BundleScan
