from math import sqrt


def score(left, right):
    dot = distance = left_norm = right_norm = total = 0.0
    for a, b in zip(left, right):
        delta = a - b
        dot += a * b
        distance += delta * delta
        left_norm += a * a
        right_norm += b * b
        total += a
    return dot + distance + dot / (sqrt(left_norm) * sqrt(right_norm)) + total


if __name__ == "__main__":
    a = [float(1 + (i // 4 * 17) % 29) for i in range(4096)]
    b = [-v if i % 4 == 3 else v for i, v in enumerate(a)]
    checksum = 0.0
    for _ in range(10000):
        checksum += score(a, b)
        a, b = b, a
    print(checksum)
