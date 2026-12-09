/-
  sort_xplore v2 — Zero-dependency Lean 4 formalization of the single-aisle
  vertical transition cost dominance in Ratliff & Rosenthal (1983).
-/

namespace SortXplore.AisleTransition

/-- Cost of traversing an aisle of length `L` from bottom (0) to `maxP` and back. -/
def bottomReturnCost (maxP : Nat) : Nat := 2 * maxP

/-- Cost of traversing from top (L) down to `minP` and back. -/
def topReturnCost (L minP : Nat) : Nat := 2 * (L - minP)

/-- Cost of a single full aisle traversal. -/
def singleTraverseCost (L : Nat) : Nat := L

/-- Cost of a double full aisle traversal. -/
def doubleTraverseCost (L : Nat) : Nat := 2 * L

/-- Cost of splitting an aisle around an internal gap of length `g <= L`. -/
def largestGapCost (L g : Nat) : Nat := 2 * (L - g)

/-- Lemma 1: Any largest-gap split with gap `g <= L` is never more expensive
    than a double full traversal. -/
theorem largestGap_le_doubleTraverse (L g : Nat) :
    largestGapCost L g ≤ doubleTraverseCost L := by
  unfold largestGapCost doubleTraverseCost
  omega

/-- Lemma 2: Choosing a wider internal gap `g1 <= g2` strictly never increases
    the split traversal cost (justifies selecting only the maximum gap per aisle). -/
theorem widerGap_dominates (L g1 g2 : Nat) (h : g1 ≤ g2) :
    largestGapCost L g2 ≤ largestGapCost L g1 := by
  unfold largestGapCost
  omega

/-- Lemma 3: Bottom-return cost is bounded by double full traversal whenever `maxP <= L`. -/
theorem bottomReturn_le_doubleTraverse (L maxP : Nat) (h : maxP ≤ L) :
    bottomReturnCost maxP ≤ doubleTraverseCost L := by
  unfold bottomReturnCost doubleTraverseCost
  omega

end SortXplore.AisleTransition
