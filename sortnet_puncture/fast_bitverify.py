"""
Fast bit-sliced 0-1 verification helpers with optional C acceleration.

If `libfastbit.so` sits next to this script and loads via ctypes, it is used;
otherwise everything falls back to vectorized NumPy (same results).

Expected C ABI (all optional-symbol checked; missing symbols => NumPy fallback):

  int64_t fb_smoke(int32_t n, int32_t m, const int32_t *ci, const int32_t *cj,
                   const uint64_t *wires /* n x words, row-major */, int64_t words);
      -> global failing-bit index (word*64+bit) of the first unsorted vector, or -1.

  int32_t fb_verify(int32_t n, int32_t m, const int32_t *ci, const int32_t *cj,
                    const uint64_t *wires, int64_t words, int32_t valid_last_bits,
                    int64_t *out, int32_t max_out);
      -> number of counterexample indices written to `out` (word*64+bit, ascending).
"""
from __future__ import annotations

import ctypes
import os
from typing import List, Optional, Sequence, Tuple

import numpy as np

Comp = Tuple[int, int]

_LIB = None


def _load_lib():
    path = os.path.join(os.path.dirname(os.path.abspath(__file__)), "libfastbit.so")
    if not os.path.isfile(path):
        return None
    try:
        lib = ctypes.CDLL(path)
        p32 = ctypes.POINTER(ctypes.c_int32)
        p64u = ctypes.POINTER(ctypes.c_uint64)
        lib.fb_smoke.argtypes = [ctypes.c_int32, ctypes.c_int32, p32, p32, p64u, ctypes.c_int64]
        lib.fb_smoke.restype = ctypes.c_int64
        lib.fb_verify.argtypes = [
            ctypes.c_int32, ctypes.c_int32, p32, p32, p64u, ctypes.c_int64,
            ctypes.c_int32, ctypes.POINTER(ctypes.c_int64), ctypes.c_int32,
        ]
        lib.fb_verify.restype = ctypes.c_int32
        return lib
    except (OSError, AttributeError):
        return None


_LIB = _load_lib()


def has_c_accel() -> bool:
    return _LIB is not None


def _net_arrays(net: Sequence[Comp]):
    m = len(net)
    ci = np.fromiter((c[0] for c in net), dtype=np.int32, count=m)
    cj = np.fromiter((c[1] for c in net), dtype=np.int32, count=m)
    return m, ci, cj


def _ptr(a: np.ndarray, ct):
    return a.ctypes.data_as(ctypes.POINTER(ct))


def _apply_np(net: Sequence[Comp], wires: np.ndarray) -> np.ndarray:
    w = np.array(wires, dtype=np.uint64, order="C", copy=True)
    for i, j in net:
        a = w[i] & w[j]
        w[j] |= w[i]
        w[i] = a
    return w


def _bad_mask_np(n: int, w: np.ndarray) -> np.ndarray:
    bad = np.zeros(w.shape[1], dtype=np.uint64)
    for i in range(n - 1):
        bad |= w[i] & ~w[i + 1]
    return bad


def _bit_to_input(wires: np.ndarray, n: int, idx: int) -> int:
    wi, bit = divmod(idx, 64)
    x = 0
    for i in range(n):
        if (int(wires[i, wi]) >> bit) & 1:
            x |= 1 << i
    return x


def fast_smoke_check(n: int, net: Sequence[Comp], smoke_wires: np.ndarray) -> Optional[int]:
    """Return a failing input bitmask (bit i = wire i), or None if all smoke vectors sort."""
    sw = np.ascontiguousarray(smoke_wires, dtype=np.uint64)
    if _LIB is not None:
        m, ci, cj = _net_arrays(net)
        r = _LIB.fb_smoke(n, m, _ptr(ci, ctypes.c_int32), _ptr(cj, ctypes.c_int32),
                          _ptr(sw, ctypes.c_uint64), sw.shape[1])
        return None if r < 0 else _bit_to_input(sw, n, int(r))
    bad = _bad_mask_np(n, _apply_np(net, sw))
    nz = np.flatnonzero(bad)
    if nz.size == 0:
        return None
    wi = int(nz[0])
    m_ = int(bad[wi])
    bit = (m_ & -m_).bit_length() - 1
    return _bit_to_input(sw, n, wi * 64 + bit)


def fast_verify_bitsliced(
    n: int,
    net: Sequence[Comp],
    base_wires: np.ndarray,
    max_counterexamples: int = 8,
    valid_last_bits: int = 0,
) -> List[int]:
    """
    Return up to `max_counterexamples` failing vector indices (word*64+bit) in
    ascending order; [] means every valid vector sorts. `valid_last_bits` (1..63)
    limits the last word to that many valid bits; 0 means all 64 are valid.
    For the full 2^n input set the index equals the input bitmask.
    """
    bw = np.ascontiguousarray(base_wires, dtype=np.uint64)
    words = bw.shape[1]
    vlb = int(valid_last_bits)
    if _LIB is not None and max_counterexamples > 0:
        m, ci, cj = _net_arrays(net)
        out = np.zeros(max_counterexamples, dtype=np.int64)
        k = _LIB.fb_verify(n, m, _ptr(ci, ctypes.c_int32), _ptr(cj, ctypes.c_int32),
                           _ptr(bw, ctypes.c_uint64), words, vlb,
                           _ptr(out, ctypes.c_int64), max_counterexamples)
        return [int(v) for v in out[:k]]

    bad = _bad_mask_np(n, _apply_np(net, bw))
    if 0 < vlb < 64 and words:
        bad[-1] &= np.uint64((1 << vlb) - 1)
    cex: List[int] = []
    for wi in np.flatnonzero(bad):
        word = int(bad[wi])
        while word and len(cex) < max_counterexamples:
            lsb = word & -word
            cex.append(int(wi) * 64 + lsb.bit_length() - 1)
            word ^= lsb
        if len(cex) >= max_counterexamples:
            break
    return cex


def pack_unique_prefix_wires(
    n: int, prefix_net: Sequence[Comp], base_wires: np.ndarray
) -> Tuple[np.ndarray, int]:
    """
    Run `prefix_net` on all inputs in `base_wires` (n <= 21), dedupe the output
    vectors, and repack them as a contiguous (n, u_words) uint64 array.
    Returns (packed_wires, valid_last_bits) where valid_last_bits is 0 when the
    last word is fully used, else the count of valid bits (1..63).
    Padding bits are zero (the all-zero vector, which always sorts).
    """
    if n > 21:
        raise ValueError("pack_unique_prefix_wires supports n <= 21")
    bw = np.ascontiguousarray(base_wires, dtype=np.uint64)
    total = bw.shape[1] * 64
    if n < 6:
        total = 1 << n  # base set only fills the low 2^n bits of word 0
    w = _apply_np(prefix_net, bw)

    codes = np.zeros(total, dtype=np.uint32)
    for i in range(n):
        bits = np.unpackbits(w[i].view(np.uint8), bitorder="little")[:total]
        codes |= bits.astype(np.uint32) << np.uint32(i)
    uniq = np.unique(codes)
    u = uniq.size

    u_words = (u + 63) // 64
    padded = u_words * 64
    out = np.zeros((n, u_words), dtype=np.uint64)
    for i in range(n):
        bits = np.zeros(padded, dtype=np.uint8)
        bits[:u] = (uniq >> np.uint32(i)) & np.uint32(1)
        out[i] = np.packbits(bits, bitorder="little").view(np.uint64)
    return np.ascontiguousarray(out), (u % 64)
