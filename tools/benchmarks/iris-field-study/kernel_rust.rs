use std::hint::black_box;
use std::time::Instant;
include!("values.rs");

fn score(left: &[f64], right: &[f64]) -> f64 {
    let (mut product, mut distance, mut norm_left, mut norm_right, mut sum) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (&a, &b) in left.iter().zip(right) {
        product += a*b;
        distance += (a-b)*(a-b);
        norm_left += a*a;
        norm_right += b*b;
        sum += a;
    }
    product + distance + product/(norm_left.sqrt()*norm_right.sqrt()) + sum
}

fn main() {
    let (mut left, mut right) = (LEFT.as_slice(), RIGHT.as_slice());
    let first = score(left, right);
    let started = Instant::now();
    let mut checksum = 0.0;
    for _ in 0..PASSES {
        checksum += score(black_box(left), black_box(right));
        std::mem::swap(&mut left, &mut right);
    }
    let elapsed = started.elapsed().as_nanos();
    println!("{checksum}\n{elapsed}\n{first}");
}
