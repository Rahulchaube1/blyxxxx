#include <array>
#include <cmath>
#include <cstdio>
#include <utility>

using Vector = std::array<double, 4096>;

// One scan shares the sums needed by the four requested statistics.
static double score(const Vector &left, const Vector &right) {
    double dot = 0, distance = 0, left_norm = 0, right_norm = 0, sum = 0;
    for (std::size_t i = 0; i < left.size(); ++i) {
        const double a = left[i], b = right[i], d = a - b;
        dot += a * b;
        distance += d * d;
        left_norm += a * a;
        right_norm += b * b;
        sum += a;
    }
    return dot + distance + dot / (std::sqrt(left_norm) * std::sqrt(right_norm)) + sum;
}

int main() {
    Vector a, b;
    for (std::size_t i = 0; i < a.size(); ++i) {
        a[i] = 1 + ((i / 4) * 17) % 29;
        b[i] = i % 4 == 3 ? -a[i] : a[i];
    }
    const Vector *left = &a, *right = &b;
    double checksum = 0;
    for (int pass = 0; pass < 10000; ++pass) {
        // Inputs remain opaque across passes, as they do at a Blyx kernel call.
        asm volatile("" : : "r"(left), "r"(right) : "memory");
        checksum += score(*left, *right);
        std::swap(left, right);
    }
    std::printf("%.17g\n", checksum);
}
