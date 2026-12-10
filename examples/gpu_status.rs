//! Estado do backend GPU (T2) para o gate do kernel QUASI-QI.
//!
//! ```text
//! cargo run --example gpu_status --features gpu
//! ```

fn main() {
    let status = aether_engine::core::gpu::status();
    println!("{}", status.summary());
}
