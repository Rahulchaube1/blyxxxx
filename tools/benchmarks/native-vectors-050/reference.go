package main

import (
	"fmt"
	"math"
)

//go:noinline
func score(left, right []float64) float64 {
	var dot, distance, leftNorm, rightNorm, sum float64
	for i, a := range left {
		b := right[i]
		d := a - b
		dot += a * b
		distance += d * d
		leftNorm += a * a
		rightNorm += b * b
		sum += a
	}
	return dot + distance + dot/(math.Sqrt(leftNorm)*math.Sqrt(rightNorm)) + sum
}

func main() {
	a, b := make([]float64, 4096), make([]float64, 4096)
	for i := range a {
		a[i] = float64(1 + (i/4*17)%29)
		b[i] = a[i]
		if i%4 == 3 {
			b[i] = -a[i]
		}
	}
	var checksum float64
	for pass := 0; pass < 10000; pass++ {
		checksum += score(a, b)
		a, b = b, a
	}
	fmt.Println(checksum)
}
