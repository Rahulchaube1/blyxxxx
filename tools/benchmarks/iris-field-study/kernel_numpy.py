from time import perf_counter_ns
import numpy as np
from values import LEFT, RIGHT, PASSES


def score(left, right):
    product = np.dot(left, right)
    delta = np.subtract(left, right)
    return product + np.dot(delta, delta) + product/(np.linalg.norm(left)*np.linalg.norm(right)) + np.sum(left)


def main():
    left, right = np.array(LEFT, dtype="float64"), np.array(RIGHT, dtype="float64")
    first = score(left, right)
    started = perf_counter_ns()
    checksum = 0.0
    for _ in range(PASSES):
        checksum += score(left, right)
        left, right = right, left
    elapsed = perf_counter_ns()-started
    print(float(checksum), elapsed, float(first), sep="\n")


if __name__ == "__main__":
    main()
