/-
  Breakpoint lower bound for burnt pancakes, for every n (strategy items 6 and 8).

  adj l  = number of places where the next plate is the successor of the one above.
  With the floor plate n+1 appended, the sorted stack has n adjacencies, and one flip
  changes only the boundary just below the flipped block, so it adds at most one.
  Hence any sorting sequence of xs has length ≥ n - adj (xs ++ [n+1]) (the breakpoint count).
-/
import BurntPancake

namespace SortXplore.Breakpoints
open SortXplore.BurntPancake

def e (a b : Int) : Nat := if b = a + 1 then 1 else 0

theorem e_le_one (a b : Int) : e a b ≤ 1 := by unfold e; split <;> omega

def adj : List Int → Nat
  | a :: b :: r => e a b + adj (b :: r)
  | _ => 0

@[simp] theorem adj_nil : adj [] = 0 := rfl
@[simp] theorem adj_single (a : Int) : adj [a] = 0 := rfl
@[simp] theorem adj_cons_cons (a b : Int) (r : List Int) : adj (a :: b :: r) = e a b + adj (b :: r) := rfl

/-- Splitting at a shared plate. -/
theorem adj_split (l : List Int) (a : Int) (m : List Int) :
    adj (l ++ a :: m) = adj (l ++ [a]) + adj (a :: m) := by
  induction l with
  | nil => simp
  | cons x l ih =>
    cases l with
    | nil => simp
    | cons y l' =>
      simp only [List.cons_append, adj_cons_cons] at ih ⊢
      omega

/-- Gluing two pieces adds at most one adjacency. -/
theorem adj_glue (A : List Int) (c : Int) (r : List Int) :
    adj A + adj (c :: r) ≤ adj (A ++ c :: r) ∧ adj (A ++ c :: r) ≤ adj A + 1 + adj (c :: r) := by
  induction A with
  | nil => simp
  | cons x A ih =>
    cases A with
    | nil => simp [e_le_one]
    | cons y A' =>
      simp only [List.cons_append, adj_cons_cons] at ih ⊢
      omega

/-- Reversing a block and turning every plate over keeps its inner adjacencies. -/
theorem adj_revneg (l : List Int) : adj (l.reverse.map (fun x => -x)) = adj l := by
  induction l with
  | nil => rfl
  | cons x l ih =>
    cases l with
    | nil => simp
    | cons y l' =>
      have h1 : (x :: y :: l').reverse.map (fun x => -x)
          = (l'.reverse.map (fun x => -x)) ++ -y :: [-x] := by simp
      have h2 : (y :: l').reverse.map (fun x => -x) = (l'.reverse.map (fun x => -x)) ++ [-y] := by simp
      rw [h1, adj_split, ← h2, ih]
      simp only [adj_cons_cons, adj_single]
      have : e (-y) (-x) = e x y := by unfold e; split <;> split <;> omega
      omega

theorem drop_append_floor (B : List Int) (f : Int) : ∃ c r, B ++ [f] = c :: r := by
  cases B with
  | nil => exact ⟨f, [], rfl⟩
  | cons b B => exact ⟨b, B ++ [f], rfl⟩

/-- One flip adds at most one adjacency (the floor plate f stays at the bottom). -/
theorem adj_flip_le (k : Nat) (xs : List Int) (f : Int) :
    adj (burntFlip k xs ++ [f]) ≤ adj (xs ++ [f]) + 1 := by
  obtain ⟨c, r, hcr⟩ := drop_append_floor (xs.drop k) f
  have hx : xs ++ [f] = xs.take k ++ c :: r := by
    rw [← hcr, ← List.append_assoc, List.take_append_drop]
  have hf : burntFlip k xs ++ [f] = (xs.take k).reverse.map (fun x => -x) ++ c :: r := by
    unfold burntFlip; rw [List.append_assoc, hcr]
  rw [hx, hf]
  have g1 := adj_glue (xs.take k) c r
  have g2 := adj_glue ((xs.take k).reverse.map (fun x => -x)) c r
  rw [adj_revneg] at g2
  omega

theorem adj_applyFlips_le (ks : List Nat) (xs : List Int) (f : Int) :
    adj (applyFlips ks xs ++ [f]) ≤ adj (xs ++ [f]) + ks.length := by
  induction ks generalizing xs with
  | nil => simp [applyFlips]
  | cons k ks ih =>
    have := ih (burntFlip k xs)
    have := adj_flip_le k xs f
    simp only [applyFlips, List.length_cons]
    omega

theorem burntGoal_succ (n : Nat) : burntGoal (n + 1) = burntGoal n ++ [((n + 1 : Nat) : Int)] := by
  simp [burntGoal, List.range_succ]

/-- The sorted stack on the floor n+1 has n adjacencies. -/
theorem adj_goal (n : Nat) : adj (burntGoal n ++ [((n + 1 : Nat) : Int)]) = n := by
  induction n with
  | zero => rfl
  | succ n ih =>
    rw [burntGoal_succ, List.append_assoc, List.singleton_append, adj_split, ih]
    simp [e]

/-- Breakpoint lower bound, every n: a sorting sequence has length ≥ n - adj. -/
theorem breakpoint_lower_bound (n : Nat) (xs : List Int) (ks : List Nat)
    (h : applyFlips ks xs = burntGoal n) :
    n ≤ adj (xs ++ [((n + 1 : Nat) : Int)]) + ks.length := by
  have := adj_applyFlips_le ks xs ((n + 1 : Nat) : Int)
  rw [h, adj_goal] at this
  exact this

/-! ## Lemma A: the good flip is unique, so a breakpoint-tight sort is the greedy chain

A flip is good if it adds one adjacency. It can only do so by putting -x0 (x0 = top plate)
right above x0's successor-to-be -x0+1. When plate values are distinct up to sign, that plate
sits in one place, so all good flips give the same stack. Hence a sort of length exactly
n - adj is forced, and if the greedy chain fails, every sort has length ≥ n - adj + 1.
-/

/-- A good flip puts the plate -x0+1 right under the flipped block. -/
theorem good_flip_shape (k : Nat) (xs : List Int) (f : Int)
    (hg : adj (burntFlip k xs ++ [f]) = adj (xs ++ [f]) + 1) :
    ∃ x0 r, xs.head? = some x0 ∧ xs.drop k ++ [f] = (-x0 + 1) :: r := by
  obtain ⟨c, r, hcr⟩ := drop_append_floor (xs.drop k) f
  have hx : xs ++ [f] = xs.take k ++ c :: r := by
    rw [← hcr, ← List.append_assoc, List.take_append_drop]
  have hf : burntFlip k xs ++ [f] = (xs.take k).reverse.map (fun x => -x) ++ c :: r := by
    unfold burntFlip; rw [List.append_assoc, hcr]
  cases hA : xs.take k with
  | nil =>
    rw [hA] at hx hf
    simp only [List.reverse_nil, List.map_nil, List.nil_append] at hx hf
    rw [hf, hx] at hg; omega
  | cons x0 A1 =>
    have hhead : xs.head? = some x0 := by
      have := List.take_append_drop k xs
      rw [hA] at this
      rw [← this]; rfl
    have hR : (x0 :: A1).reverse.map (fun x => -x) ++ c :: r
        = A1.reverse.map (fun x => -x) ++ (-x0) :: c :: r := by simp
    have hR2 : (x0 :: A1).reverse.map (fun x => -x) = A1.reverse.map (fun x => -x) ++ [-x0] := by simp
    rw [hA] at hx hf
    rw [hf, hR, adj_split, ← hR2, adj_revneg, hx] at hg
    have g1 := (adj_glue (x0 :: A1) c r).1
    simp only [adj_cons_cons] at hg
    have he : e (-x0) c = 1 := by have := e_le_one (-x0) c; omega
    have hc : c = -x0 + 1 := by unfold e at he; split at he <;> omega
    exact ⟨x0, r, hhead, by rw [hcr, hc]⟩

/-- In a list whose images are distinct, two splits at the same element agree. -/
theorem split_unique {g : Int → Nat} : ∀ (P1 P2 r1 r2 : List Int) (v : Int),
    P1 ++ v :: r1 = P2 ++ v :: r2 → ((P1 ++ v :: r1).map g).Nodup → P1 = P2 ∧ r1 = r2
  | [], [], r1, r2, v, h, _ => by simp at h; exact ⟨rfl, h⟩
  | [], y :: P2, r1, r2, v, h, hn => by
    simp only [List.nil_append, List.cons_append, List.cons.injEq] at h
    obtain ⟨rfl, rfl⟩ := h
    simp at hn
  | y :: P1, [], r1, r2, v, h, hn => by
    simp only [List.nil_append, List.cons_append, List.cons.injEq] at h
    obtain ⟨rfl, rfl⟩ := h
    simp at hn
  | y :: P1, z :: P2, r1, r2, v, h, hn => by
    simp only [List.cons_append, List.cons.injEq] at h
    obtain ⟨rfl, h⟩ := h
    simp only [List.cons_append, List.map_cons, List.nodup_cons] at hn
    obtain ⟨h1, h2⟩ := split_unique P1 P2 r1 r2 v h hn.2
    exact ⟨by rw [h1], h2⟩

/-- Plates distinct up to sign: then every good flip gives the same stack. -/
theorem good_flip_unique (k1 k2 : Nat) (xs : List Int) (f : Int)
    (hn : ((xs ++ [f]).map Int.natAbs).Nodup)
    (h1 : adj (burntFlip k1 xs ++ [f]) = adj (xs ++ [f]) + 1)
    (h2 : adj (burntFlip k2 xs ++ [f]) = adj (xs ++ [f]) + 1) :
    burntFlip k1 xs = burntFlip k2 xs := by
  obtain ⟨x1, r1, hh1, hd1⟩ := good_flip_shape k1 xs f h1
  obtain ⟨x2, r2, hh2, hd2⟩ := good_flip_shape k2 xs f h2
  rw [hh1] at hh2; cases hh2
  have e1 : xs ++ [f] = xs.take k1 ++ (-x1 + 1) :: r1 := by
    rw [← hd1, ← List.append_assoc, List.take_append_drop]
  have e2 : xs ++ [f] = xs.take k2 ++ (-x1 + 1) :: r2 := by
    rw [← hd2, ← List.append_assoc, List.take_append_drop]
  rw [e1] at hn
  obtain ⟨ht, hr⟩ := split_unique (g := Int.natAbs) _ _ _ _ _ (e1.symm.trans e2) hn
  have hdrop : xs.drop k1 = xs.drop k2 := by
    apply List.append_cancel_right (bs := [f]); rw [hd1, hd2, hr]
  unfold burntFlip; rw [ht, hdrop]

/-- Flips keep the plates distinct up to sign. -/
theorem nodup_flip (k : Nat) (xs : List Int) (f : Int)
    (hn : ((xs ++ [f]).map Int.natAbs).Nodup) : ((burntFlip k xs ++ [f]).map Int.natAbs).Nodup := by
  have hp : ((burntFlip k xs ++ [f]).map Int.natAbs).Perm ((xs ++ [f]).map Int.natAbs) := by
    have hl : (burntFlip k xs ++ [f]).map Int.natAbs
        = ((xs.take k).map Int.natAbs).reverse ++ ((xs.drop k ++ [f]).map Int.natAbs) := by
      unfold burntFlip
      simp [List.map_reverse, Function.comp_def, Int.natAbs_neg]
    have hr : (xs ++ [f]).map Int.natAbs
        = (xs.take k).map Int.natAbs ++ ((xs.drop k ++ [f]).map Int.natAbs) := by
      rw [← List.map_append, ← List.append_assoc, List.take_append_drop]
    rw [hl, hr]
    exact List.Perm.append_right _ (List.reverse_perm _)
  exact hp.nodup_iff.mpr hn

/-- The first good flip among 1..len, if any. -/
def goodFlip (xs : List Int) (f : Int) : Option Nat :=
  (List.range' 1 xs.length).find? (fun k => adj (burntFlip k xs ++ [f]) == adj (xs ++ [f]) + 1)

/-- Follow good flips for at most `fuel` steps; true iff the sorted stack is reached. -/
def chainSorts (n : Nat) : Nat → List Int → Bool
  | 0, xs => xs == burntGoal n
  | fuel + 1, xs =>
    if xs = burntGoal n then true else
    match goodFlip xs ((n + 1 : Nat) : Int) with
    | none => false
    | some k => chainSorts n fuel (burntFlip k xs)

theorem burntFlip_min (k : Nat) (xs : List Int) : burntFlip (min k xs.length) xs = burntFlip k xs := by
  by_cases hk : k ≤ xs.length
  · rw [Nat.min_eq_left hk]
  · have hk' : xs.length ≤ k := by omega
    rw [Nat.min_eq_right hk']
    unfold burntFlip
    rw [List.take_of_length_le hk', List.take_of_length_le (Nat.le_refl _),
        List.drop_of_length_le hk', List.drop_of_length_le (Nat.le_refl _)]

/-- A sort of length exactly n - adj is the greedy chain, so the chain succeeds. -/
theorem tight_chain (n : Nat) : ∀ (ks : List Nat) (xs : List Int),
    ((xs ++ [((n + 1 : Nat) : Int)]).map Int.natAbs).Nodup →
    applyFlips ks xs = burntGoal n →
    adj (xs ++ [((n + 1 : Nat) : Int)]) + ks.length = n →
    chainSorts n ks.length xs = true := by
  intro ks
  induction ks with
  | nil =>
    intro xs _ h _
    simp only [applyFlips] at h
    simp [chainSorts, h]
  | cons k ks ih =>
    intro xs hn h ht
    simp only [List.length_cons, chainSorts]
    by_cases hg : xs = burntGoal n
    · simp [hg]
    · simp only [hg, if_false]
      have hlow := adj_applyFlips_le ks (burntFlip k xs) ((n + 1 : Nat) : Int)
      simp only [applyFlips] at h
      rw [h, adj_goal] at hlow
      have hup := adj_flip_le k xs ((n + 1 : Nat) : Int)
      simp only [List.length_cons] at ht
      have hgood : adj (burntFlip k xs ++ [((n + 1 : Nat) : Int)])
          = adj (xs ++ [((n + 1 : Nat) : Int)]) + 1 := by omega
      have hrest := ih (burntFlip k xs) (nodup_flip k xs _ hn) h (by omega)
      cases hf : goodFlip xs ((n + 1 : Nat) : Int) with
      | none =>
        exfalso
        unfold goodFlip at hf
        rw [List.find?_eq_none] at hf
        -- k' = min k len is a good flip in the searched range
        have hk0 : k ≠ 0 := by
          intro h0; subst h0
          have : burntFlip 0 xs = xs := by simp [burntFlip]
          rw [this] at hgood; omega
        have hlen : xs.length ≠ 0 := by
          intro h0
          have : xs = [] := List.eq_nil_of_length_eq_zero h0
          subst this
          have : burntFlip k ([] : List Int) = [] := by simp [burntFlip]
          rw [this] at hgood; omega
        apply hf (min k xs.length)
        · rw [List.mem_range'_1]; omega
        · rw [burntFlip_min, beq_iff_eq]; exact hgood
      | some k' =>
        have hk' := List.find?_some hf
        simp only [beq_iff_eq] at hk'
        show chainSorts n ks.length (burntFlip k' xs) = true
        rw [good_flip_unique k' k xs _ hn hk' hgood]
        exact hrest

/-- Lemma A, every n: if the greedy chain does not sort xs, every sort of xs is at least
    one flip longer than the breakpoint bound. -/
theorem chain_fail_lower_bound (n : Nat) (xs : List Int) (ks : List Nat)
    (hn : ((xs ++ [((n + 1 : Nat) : Int)]).map Int.natAbs).Nodup)
    (h : applyFlips ks xs = burntGoal n)
    (hc : chainSorts n (n - adj (xs ++ [((n + 1 : Nat) : Int)])) xs = false) :
    n + 1 ≤ adj (xs ++ [((n + 1 : Nat) : Int)]) + ks.length := by
  have hb := breakpoint_lower_bound n xs ks h
  by_cases heq : adj (xs ++ [((n + 1 : Nat) : Int)]) + ks.length = n
  · have := tight_chain n ks xs hn h heq
    have hl : ks.length = n - adj (xs ++ [((n + 1 : Nat) : Int)]) := by omega
    rw [hl, hc] at this; cases this
  · omega

/-- Example: the all-burnt stack of 6 needs at least 7 flips by Lemma A alone. -/
example (ks : List Nat) (h : applyFlips ks (burntInit 6) = burntGoal 6) : 7 ≤ ks.length := by
  have := chain_fail_lower_bound 6 (burntInit 6) ks (by decide) h (by decide)
  have h0 : adj (burntInit 6 ++ [((6 + 1 : Nat) : Int)]) = 0 := by decide
  omega

end SortXplore.Breakpoints
