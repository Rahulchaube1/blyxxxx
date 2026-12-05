use std::hint::black_box;

fn score(left: &[f64], right: &[f64]) -> f64 {
    let (mut dot, mut distance, mut left_norm, mut right_norm, mut sum) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&a, &b) in left.iter().zip(right) {
        let d = a - b;
        dot += a * b;
        distance += d * d;
        left_norm += a * a;
        right_norm += b * b;
        sum += a;
    }
    dot + distance + dot / (left_norm.sqrt() * right_norm.sqrt()) + sum
}

fn main() {
    let a: Vec<f64> = (0..4096).map(|i| (1 + (i / 4 * 17) % 29) as f64).collect();
    let b: Vec<f64> = a.iter().enumerate().map(|(i, &v)| if i % 4 == 3 { -v } else { v }).collect();
    let (mut left, mut right) = (a.as_slice(), b.as_slice());
    let mut checksum = 0.0;
    for _ in 0..10000 {
        checksum += score(black_box(left), black_box(right));
        std::mem::swap(&mut left, &mut right);
    }
    println!("{checksum}");
}
