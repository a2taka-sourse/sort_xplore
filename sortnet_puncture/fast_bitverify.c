/*
 * fast_bitverify.c - AVX2 bit-parallel sorting-network verifiers.
 *
 * Build (gcc/clang): gcc -O3 -mavx2 -shared -o fast_bitverify.dll fast_bitverify.c
 * Build (MSVC):      cl /O2 /arch:AVX2 /LD fast_bitverify.c
 *
 * Wire layout: wires are (n, num_words) row-major uint64; bit b of word w of wire k
 * is wire k's value for test vector (w*64 + b). A comparator (i, j) with i < j
 * puts min on wire i (AND) and max on wire j (OR). Sorted output means
 * regs[0] <= regs[1] <= ... <= regs[n-1], so a violation is regs[k] & ~regs[k+1].
 */
#include <stdint.h>
#include <immintrin.h>

#ifdef _WIN32
#define API __declspec(dllexport)
#else
#define API __attribute__((visibility("default")))
#endif

#if defined(__GNUC__) || defined(__clang__)
#define AVX2_TARGET __attribute__((target("avx2")))
#define CTZ64(x) __builtin_ctzll(x)
#else
#define AVX2_TARGET
#include <intrin.h>
static inline int CTZ64(uint64_t x) { unsigned long r; _BitScanForward64(&r, x); return (int)r; }
#endif

/* Rebuild the n-bit input vector for bit `b` of word `w`. */
static uint64_t gather_mask(int n, const uint64_t *wires, int num_words, int w, int b)
{
    uint64_t mask = 0;
    for (int k = 0; k < n; k++)
        mask |= ((wires[(size_t)k * num_words + w] >> b) & 1ULL) << k;
    return mask;
}

AVX2_TARGET
API int smoke_check_u64(int n, int m, const int32_t *comps, const uint64_t *smoke_wires,
                        int num_words, uint64_t *out_fail_vec)
{
    if (n < 1 || n > 64 || m < 0 || num_words < 0) return 0;

    int w = 0;
    for (; w + 4 <= num_words; w += 4) {
        __m256i regs[64];
        for (int k = 0; k < n; k++)
            regs[k] = _mm256_loadu_si256((const __m256i *)(smoke_wires + (size_t)k * num_words + w));
        for (int c = 0; c < m; c++) {
            int i = comps[2 * c], j = comps[2 * c + 1];
            __m256i a = regs[i], b = regs[j];
            regs[i] = _mm256_and_si256(a, b);
            regs[j] = _mm256_or_si256(a, b);
        }
        __m256i bad = _mm256_setzero_si256();
        for (int k = 0; k + 1 < n; k++)
            bad = _mm256_or_si256(bad, _mm256_andnot_si256(regs[k + 1], regs[k]));
        if (!_mm256_testz_si256(bad, bad)) {
            uint64_t tmp[4];
            _mm256_storeu_si256((__m256i *)tmp, bad);
            for (int l = 0; l < 4; l++) {
                if (tmp[l]) {
                    int bit = CTZ64(tmp[l]);
                    *out_fail_vec = gather_mask(n, smoke_wires, num_words, w + l, bit);
                    return 1;
                }
            }
        }
    }

    for (; w < num_words; w++) {
        uint64_t regs[64];
        for (int k = 0; k < n; k++) regs[k] = smoke_wires[(size_t)k * num_words + w];
        for (int c = 0; c < m; c++) {
            int i = comps[2 * c], j = comps[2 * c + 1];
            uint64_t a = regs[i], b = regs[j];
            regs[i] = a & b;
            regs[j] = a | b;
        }
        uint64_t bad = 0;
        for (int k = 0; k + 1 < n; k++) bad |= regs[k] & ~regs[k + 1];
        if (bad) {
            *out_fail_vec = gather_mask(n, smoke_wires, num_words, w, CTZ64(bad));
            return 1;
        }
    }
    return 0;
}

AVX2_TARGET
API int verify_bitsliced_u64(int n, int m, const int32_t *comps, const uint64_t *in_wires,
                             int num_words, int valid_last_bits, int32_t *out_cex, int max_cex)
{
    if (n < 1 || n > 24 || m < 0 || num_words <= 0) return 0;

    const int mask_last = (valid_last_bits > 0 && valid_last_bits < 64);
    const uint64_t last_mask = mask_last ? ((1ULL << valid_last_bits) - 1ULL) : ~0ULL;
    int count = 0;

    int w = 0;
    for (; w + 4 <= num_words; w += 4) {
        __m256i regs[24];
        for (int k = 0; k < n; k++)
            regs[k] = _mm256_loadu_si256((const __m256i *)(in_wires + (size_t)k * num_words + w));
        for (int c = 0; c < m; c++) {
            int i = comps[2 * c], j = comps[2 * c + 1];
            __m256i a = regs[i], b = regs[j];
            regs[i] = _mm256_and_si256(a, b);
            regs[j] = _mm256_or_si256(a, b);
        }
        __m256i bad = _mm256_setzero_si256();
        for (int k = 0; k + 1 < n; k++)
            bad = _mm256_or_si256(bad, _mm256_andnot_si256(regs[k + 1], regs[k]));

        uint64_t tmp[4];
        _mm256_storeu_si256((__m256i *)tmp, bad);
        if (w + 3 == num_words - 1) tmp[3] &= last_mask;
        for (int l = 0; l < 4; l++) {
            uint64_t x = tmp[l];
            while (x) {
                int bit = CTZ64(x);
                x &= x - 1;
                if (count < max_cex && out_cex) out_cex[count] = (int32_t)((w + l) * 64 + bit);
                count++;
            }
        }
    }

    for (; w < num_words; w++) {
        uint64_t regs[24];
        for (int k = 0; k < n; k++) regs[k] = in_wires[(size_t)k * num_words + w];
        for (int c = 0; c < m; c++) {
            int i = comps[2 * c], j = comps[2 * c + 1];
            uint64_t a = regs[i], b = regs[j];
            regs[i] = a & b;
            regs[j] = a | b;
        }
        uint64_t bad = 0;
        for (int k = 0; k + 1 < n; k++) bad |= regs[k] & ~regs[k + 1];
        if (w == num_words - 1) bad &= last_mask;
        while (bad) {
            int bit = CTZ64(bad);
            bad &= bad - 1;
            if (count < max_cex && out_cex) out_cex[count] = (int32_t)(w * 64 + bit);
            count++;
        }
    }
    /* Return number of entries stored in out_cex (capped at max_cex); >0 iff any failure. */
    return (max_cex > 0 && count > max_cex) ? max_cex : count;
}
