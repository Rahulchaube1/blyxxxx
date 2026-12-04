// Blyx Static Tensor Library (blyx-std::tensor)
// Created by Rahul Chaube — https://blyx-lang.space
// Open Source — MIT + Apache 2.0
// Repository: https://github.com/Blyx-lang-space/blyx

/// Numeric scalar trait supporting static-shape Blyx tensors.
pub trait TensorScalar: Copy + Default {
    fn zero() -> Self;
    fn one() -> Self;
}

macro_rules! impl_scalar {
    ($($t:ty => $z:expr, $o:expr);* $(;)?) => {
        $(
            impl TensorScalar for $t {
                #[inline]
                fn zero() -> Self { $z }
                #[inline]
                fn one() -> Self { $o }
            }
        )*
    };
}

impl_scalar!(
    f32 => 0.0, 1.0;
    f64 => 0.0, 1.0;
    i32 => 0, 1;
    i64 => 0, 1;
    u32 => 0, 1;
    u64 => 0, 1;
    usize => 0, 1;
);

#[derive(Debug, Clone, PartialEq)]
pub struct Tensor<T, const D1: usize, const D2: usize> {
    data: Vec<T>,
}

impl<T: Copy + Default, const D1: usize, const D2: usize> Tensor<T, D1, D2> {
    pub fn zeros() -> Self {
        Self { data: vec![T::default(); D1 * D2] }
    }

    pub fn from_vec(data: Vec<T>) -> Result<Self, String> {
        if data.len() != D1 * D2 {
            return Err(format!(
                "tensor shape mismatch: expected {} elements ({D1}x{D2}), got {}",
                D1 * D2,
                data.len()
            ));
        }
        Ok(Self { data })
    }

    pub fn from_slice(slice: &[T]) -> Result<Self, String> {
        Self::from_vec(slice.to_vec())
    }

    #[inline]
    pub fn shape(&self) -> (usize, usize) {
        (D1, D2)
    }

    #[inline]
    pub fn as_slice(&self) -> &[T] {
        &self.data
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.data
    }

    #[inline]
    pub fn get(&self, row: usize, col: usize) -> Option<T> {
        if row < D1 && col < D2 { Some(self.data[row * D2 + col]) } else { None }
    }

    #[inline]
    pub fn set(&mut self, row: usize, col: usize, val: T) -> bool {
        if row < D1 && col < D2 {
            self.data[row * D2 + col] = val;
            true
        } else {
            false
        }
    }

    /// Cache-tiled matrix transpose `(D1 x D2) -> (D2 x D1)`.
    pub fn transpose(&self) -> Tensor<T, D2, D1> {
        let mut out = vec![T::default(); D1 * D2];
        const TILE: usize = 32;
        let mut r0 = 0;
        while r0 < D1 {
            let r_end = (r0 + TILE).min(D1);
            let mut c0 = 0;
            while c0 < D2 {
                let c_end = (c0 + TILE).min(D2);
                for r in r0..r_end {
                    let row_off = r * D2;
                    for c in c0..c_end {
                        out[c * D1 + r] = self.data[row_off + c];
                    }
                }
                c0 += TILE;
            }
            r0 += TILE;
        }
        Tensor { data: out }
    }
}

impl<T: TensorScalar, const D1: usize, const D2: usize> Tensor<T, D1, D2> {
    pub fn ones() -> Self {
        Self { data: vec![T::one(); D1 * D2] }
    }

    pub fn full(value: T) -> Self {
        Self { data: vec![value; D1 * D2] }
    }
}

impl<const D1: usize, const D2: usize> Tensor<f64, D1, D2> {
    /// Element-wise addition.
    pub fn add(&self, rhs: &Self) -> Self {
        let data = self.data.iter().zip(&rhs.data).map(|(&a, &b)| a + b).collect();
        Self { data }
    }

    /// Element-wise subtraction.
    pub fn sub(&self, rhs: &Self) -> Self {
        let data = self.data.iter().zip(&rhs.data).map(|(&a, &b)| a - b).collect();
        Self { data }
    }

    /// Element-wise Hadamard product.
    pub fn mul(&self, rhs: &Self) -> Self {
        let data = self.data.iter().zip(&rhs.data).map(|(&a, &b)| a * b).collect();
        Self { data }
    }

    /// Scalar multiplication.
    pub fn scale(&self, factor: f64) -> Self {
        let data = self.data.iter().map(|&x| x * factor).collect();
        Self { data }
    }

    /// Element-wise ReLU activation.
    pub fn relu(&self) -> Self {
        let data = self.data.iter().map(|&x| if x > 0.0 { x } else { 0.0 }).collect();
        Self { data }
    }

    /// Row-wise numerically stable softmax.
    pub fn softmax_rows(&self) -> Self {
        let mut data = vec![0.0; D1 * D2];
        for r in 0..D1 {
            let row = &self.data[r * D2..(r + 1) * D2];
            let max_v = row.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let mut sum = 0.0;
            for c in 0..D2 {
                let e = (row[c] - max_v).exp();
                data[r * D2 + c] = e;
                sum += e;
            }
            if sum > 0.0 {
                let inv = 1.0 / sum;
                for c in 0..D2 {
                    data[r * D2 + c] *= inv;
                }
            }
        }
        Self { data }
    }

    /// 4-way unrolled inner product over flattened elements.
    pub fn dot(&self, rhs: &Self) -> f64 {
        dot_f64_slice(&self.data, &rhs.data)
    }

    /// Cache-blocked ikj matrix multiplication `(D1 x D2) * (D2 x D3) -> (D1 x D3)`.
    /// Uses cache blocking + AVX2/FMA acceleration on x86_64 when available.
    pub fn matmul<const D3: usize>(&self, rhs: &Tensor<f64, D2, D3>) -> Tensor<f64, D1, D3> {
        let mut out = vec![0.0f64; D1 * D3];
        const BK: usize = 64;
        const BJ: usize = 64;

        let mut k0 = 0;
        while k0 < D2 {
            let k_end = (k0 + BK).min(D2);
            let mut j0 = 0;
            while j0 < D3 {
                let j_end = (j0 + BJ).min(D3);
                for i in 0..D1 {
                    let c_row = &mut out[i * D3 + j0..i * D3 + j_end];
                    for k in k0..k_end {
                        let a_ik = self.data[i * D2 + k];
                        let b_row = &rhs.data[k * D3 + j0..k * D3 + j_end];
                        axpy_f64(a_ik, b_row, c_row);
                    }
                }
                j0 += BJ;
            }
            k0 += BK;
        }

        Tensor { data: out }
    }
}

#[inline]
fn axpy_f64(a: f64, x: &[f64], y: &mut [f64]) {
    debug_assert_eq!(x.len(), y.len());
    #[cfg(target_arch = "x86_64")]
    {
        if x.len() >= 8
            && std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
        {
            unsafe { avx2_axpy_f64(a, x, y) };
            return;
        }
    }
    for (yi, &xi) in y.iter_mut().zip(x.iter()) {
        *yi += a * xi;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn avx2_axpy_f64(a: f64, x: &[f64], y: &mut [f64]) {
    use std::arch::x86_64::*;
    unsafe {
        let len = x.len();
        let px = x.as_ptr();
        let py = y.as_mut_ptr();
        let va = _mm256_set1_pd(a);
        let mut i = 0;
        while i + 8 <= len {
            let vx0 = _mm256_loadu_pd(px.add(i));
            let vy0 = _mm256_loadu_pd(py.add(i));
            let vx1 = _mm256_loadu_pd(px.add(i + 4));
            let vy1 = _mm256_loadu_pd(py.add(i + 4));
            _mm256_storeu_pd(py.add(i), _mm256_fmadd_pd(va, vx0, vy0));
            _mm256_storeu_pd(py.add(i + 4), _mm256_fmadd_pd(va, vx1, vy1));
            i += 8;
        }
        while i < len {
            *py.add(i) += a * *px.add(i);
            i += 1;
        }
    }
}

#[inline]
fn dot_f64_slice(a: &[f64], b: &[f64]) -> f64 {
    let mut s0 = 0.0;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    let mut s3 = 0.0;
    let ca = a.chunks_exact(4);
    let cb = b.chunks_exact(4);
    let ra = ca.remainder();
    let rb = cb.remainder();
    for (x, y) in ca.zip(cb) {
        s0 += x[0] * y[0];
        s1 += x[1] * y[1];
        s2 += x[2] * y[2];
        s3 += x[3] * y[3];
    }
    let mut total = (s0 + s1) + (s2 + s3);
    for (&x, &y) in ra.iter().zip(rb.iter()) {
        total += x * y;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ones_and_transpose_are_exact() {
        let ones = Tensor::<f64, 2, 3>::ones();
        assert!(ones.as_slice().iter().all(|&x| x == 1.0));

        let m = Tensor::<i64, 2, 3>::from_slice(&[1, 2, 3, 4, 5, 6]).unwrap();
        let t = m.transpose();
        assert_eq!(t.shape(), (3, 2));
        assert_eq!(t.as_slice(), &[1, 4, 2, 5, 3, 6]);
    }

    #[test]
    fn matmul_and_activations_work() {
        let a = Tensor::<f64, 2, 3>::from_slice(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).unwrap();
        let b = Tensor::<f64, 3, 2>::from_slice(&[7.0, 8.0, 9.0, 10.0, 11.0, 12.0]).unwrap();
        let c = a.matmul(&b);
        assert_eq!(c.as_slice(), &[58.0, 64.0, 139.0, 154.0]);

        let r = Tensor::<f64, 1, 4>::from_slice(&[-2.0, 0.0, 3.0, -0.5]).unwrap().relu();
        assert_eq!(r.as_slice(), &[0.0, 0.0, 3.0, 0.0]);

        let sm = Tensor::<f64, 1, 2>::from_slice(&[0.0, 0.0]).unwrap().softmax_rows();
        assert!((sm.as_slice()[0] - 0.5).abs() < 1e-12);
        assert!((sm.as_slice()[1] - 0.5).abs() < 1e-12);
    }
}
