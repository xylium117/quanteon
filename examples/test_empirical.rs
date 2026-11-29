use quanteon_core::distributions::{Empirical, Distribution};
use quanteon_core::rng::{Rng, Pcg64};

fn main() {
    let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
    let emp_interp = Empirical::new(data.clone(), true).unwrap();
    
    println!("CDF values:");
    for x in &data {
        println!("  cdf({}) = {}", x, emp_interp.cdf(*x));
    }
    
    println!("\nQuantile values:");
    for p in [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0] {
        println!("  quantile({}) = {}", p, emp_interp.quantile(p).unwrap());
    }
    
    println!("\nStep function:");
    let emp = Empirical::new(data, false).unwrap();
    for p in [0.0, 0.1, 0.2, 0.21, 0.5, 1.0] {
        println!("  quantile({}) = {}", p, emp.quantile(p).unwrap());
    }
}
